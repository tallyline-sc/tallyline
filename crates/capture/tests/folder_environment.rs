// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Folder assignment through the public capture policy.

#![expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]

use tallyline_capture::api::LocalTimeZone;
use tallyline_capture::api::model::{
    CaptureOrigin, CaptureTime, CaptureTimeSettings, EnvironmentChoice, EnvironmentSource,
    FileArrival, FolderAssignment, FolderEvidence, FrozenAssignment, ImportedCapture,
    LocalResolution, PendingReason,
};
use tallyline_game::api::GameVersionHistory;
use tallyline_game::api::model::{
    EnvironmentMapping, GameEnvironment, GameVersion, ObservationError, VersionAtCapture,
};
use tallyline_shared_kernel::api::model::{CaptureId, CivilTime, Timestamp, UexEnvironment};

const CAPTURED: Timestamp = Timestamp::from_seconds(10);

struct NoZone;

impl LocalTimeZone for NoZone {
    fn resolve(&self, _: CivilTime) -> LocalResolution {
        LocalResolution::Unavailable
    }
}

const ID: CaptureId = CaptureId::from_sha256([1; 32]);

fn origin(arrival: FileArrival) -> CaptureOrigin {
    let time = CaptureTime::from_file(
        None,
        CAPTURED,
        arrival,
        &NoZone,
        CaptureTimeSettings::default(),
    );
    CaptureOrigin { id: ID, time }
}

fn watched() -> CaptureOrigin {
    origin(FileArrival::Watched {
        first_seen: CAPTURED,
    })
}

fn automatic(channel: GameEnvironment) -> FolderEvidence {
    FolderEvidence {
        from_path: Some(channel),
        ..FolderEvidence::default()
    }
}

fn eptu_on_live() -> EnvironmentMapping {
    EnvironmentMapping::default().with_environment(GameEnvironment::Eptu, UexEnvironment::Live)
}

#[test]
fn r_cap_3_q_folder__stored_assignments_keep_the_original_mapping_and_require_real_conflicts() {
    let history = patch_gap().expect("observations");
    let imported =
        ImportedCapture::from_folder(watched(), automatic(GameEnvironment::Eptu), &eptu_on_live());
    let bound = FrozenAssignment::Bound {
        channel: GameEnvironment::Eptu,
        environment: UexEnvironment::Live,
        source: EnvironmentSource::Path,
    };
    assert_eq!(imported.assignment(), bound);
    let restored = ImportedCapture::reconstitute(imported.origin(), bound).expect("bound capture");
    let FolderAssignment::Ready(ready) = restored.resolve(&history) else {
        panic!("a stored binding needs no new choice");
    };
    assert_eq!(ready.origin(), watched());
    assert_eq!(ready.channel(), GameEnvironment::Eptu);
    assert_eq!(ready.environment(), UexEnvironment::Live);
    assert_eq!(ready.source(), EnvironmentSource::Path);

    let conflict = |observed| {
        FrozenAssignment::Pending(PendingReason::Conflict {
            folder: GameEnvironment::Ptu,
            observed,
        })
    };
    assert!(ImportedCapture::reconstitute(watched(), conflict(GameEnvironment::Ptu)).is_none());
    let pending = with_observation(automatic(GameEnvironment::Ptu));
    assert_eq!(pending.assignment(), conflict(GameEnvironment::Eptu));
    let restored = ImportedCapture::reconstitute(pending.origin(), pending.assignment())
        .expect("different channels can have different mappings");
    let FolderAssignment::EnvironmentPending(choice) = restored.resolve(&history) else {
        panic!("a stored conflict still needs a choice");
    };
    assert_eq!(
        FrozenAssignment::Pending(choice.reason()),
        pending.assignment()
    );
}

#[test]
fn r_cap_3_q_folder__first_fetch_uses_the_mapping_at_import() {
    let mut history = GameVersionHistory::default();
    let imported =
        ImportedCapture::from_folder(watched(), automatic(GameEnvironment::Eptu), &eptu_on_live());
    let FolderAssignment::Imported(waiting) = imported.resolve(&history) else {
        panic!("no version fetch has succeeded");
    };
    assert_eq!(waiting.origin(), watched());
    history
        .observe(CAPTURED, "4.9", Some("test"))
        .expect("observation");
    let FolderAssignment::Ready(ready) = waiting.resolve(&history) else {
        panic!("the mapped folder is known");
    };
    assert_eq!(ready.source(), EnvironmentSource::Path);
    assert_eq!(ready.origin(), watched());
    assert_eq!(ready.channel(), GameEnvironment::Eptu);
    assert_eq!(ready.environment(), UexEnvironment::Live);
    assert_eq!(
        ready.version(),
        VersionAtCapture::Certain(GameVersion::new("4.9").expect("label"))
    );
}

#[test]
fn r_cap_3_q_folder__unrecognised_folder_waits_then_accepts_an_explicit_choice() {
    let mut history = GameVersionHistory::default();
    let mapping = EnvironmentMapping::default();
    let imported = ImportedCapture::from_folder(watched(), FolderEvidence::default(), &mapping);
    let FolderAssignment::Imported(waiting) = imported.resolve(&history) else {
        panic!("no version fetch has succeeded");
    };
    history.observe(CAPTURED, "4.9", None).expect("observation");
    let FolderAssignment::EnvironmentPending(pending) = waiting.resolve(&history) else {
        panic!("a missing folder channel needs a choice");
    };
    assert_eq!(pending.reason(), PendingReason::UnknownFolder);
    let ready = pending
        .assign_environment(GameEnvironment::TechPreview, &mapping, &history)
        .expect("recorded fetch with no PTU label");
    assert_eq!(ready.origin(), watched());
    assert_eq!(ready.channel(), GameEnvironment::TechPreview);
    assert_eq!(ready.environment(), UexEnvironment::Ptu);
    assert_eq!(ready.source(), EnvironmentSource::User);
    assert_eq!(ready.version(), VersionAtCapture::Unknown);
}

fn patch_gap() -> Result<GameVersionHistory, ObservationError> {
    let mut history = GameVersionHistory::default();
    history.observe(Timestamp::from_seconds(9), "live", Some("old"))?;
    history.observe(Timestamp::from_seconds(12), "live", Some("new"))?;
    Ok(history)
}

fn configured(choice: EnvironmentChoice) -> ImportedCapture {
    let evidence = FolderEvidence {
        choice,
        ..automatic(GameEnvironment::Live)
    };
    ImportedCapture::from_folder(watched(), evidence, &EnvironmentMapping::default())
}

#[test]
fn r_cap_3_q_folder__fixed_channel_overrides_the_path_and_preserves_a_patch_gap() {
    let history = patch_gap().expect("two distinct patches");
    let imported = configured(EnvironmentChoice::Fixed(GameEnvironment::Eptu));
    let FolderAssignment::Ready(ready) = imported.resolve(&history) else {
        panic!("a fixed channel overrides the known directory");
    };
    assert_eq!(ready.source(), EnvironmentSource::Fixed);
    assert_eq!(ready.channel(), GameEnvironment::Eptu);
    assert_eq!(ready.environment(), UexEnvironment::Ptu);
    assert_eq!(
        ready.version(),
        VersionAtCapture::Uncertain {
            version: GameVersion::new("old").expect("label"),
            alternative: Some(GameVersion::new("new").expect("label")),
        }
    );
}

#[test]
fn r_cap_3_q_folder__asking_always_requires_a_choice_even_with_a_known_path() {
    let history = patch_gap().expect("two distinct patches");
    let mapping = EnvironmentMapping::default();
    let imported = configured(EnvironmentChoice::AskEveryImage);
    let FolderAssignment::EnvironmentPending(pending) = imported.resolve(&history) else {
        panic!("a known directory cannot bypass a requested choice");
    };
    assert_eq!(pending.origin(), watched());
    assert_eq!(pending.reason(), PendingReason::AskEveryImage);
    let pending = pending
        .assign_environment(
            GameEnvironment::Live,
            &mapping,
            &GameVersionHistory::default(),
        )
        .expect_err("missing history preserves the pending image");
    let ready = pending
        .assign_environment(GameEnvironment::Ptu, &mapping, &history)
        .expect("user choice");
    assert_eq!(
        ready.version().alternative(),
        Some(GameVersion::new("new").expect("label"))
    );
}

fn with_observation(evidence: FolderEvidence) -> ImportedCapture {
    let evidence = FolderEvidence {
        observed_at_capture: Some(GameEnvironment::Eptu),
        ..evidence
    };
    ImportedCapture::from_folder(watched(), evidence, &eptu_on_live())
}

#[test]
fn r_cap_3_q_folder__different_channels_on_the_same_mapped_target_agree() {
    let mut history = GameVersionHistory::default();
    history
        .observe(Timestamp::from_seconds(9), "live", Some("test"))
        .expect("observation");
    let imported = with_observation(automatic(GameEnvironment::Hotfix));
    let FolderAssignment::Ready(ready) = imported.resolve(&history) else {
        panic!("different channel names map to the same target");
    };
    assert_eq!(ready.channel(), GameEnvironment::Hotfix);
    assert_eq!(
        ready.version(),
        VersionAtCapture::Provisional(GameVersion::new("live").expect("label"))
    );
}

#[test]
fn r_cap_3_q_folder__an_observation_cannot_fill_in_a_missing_channel() {
    let history = patch_gap().expect("observations");
    let imported = with_observation(FolderEvidence::default());
    let FolderAssignment::EnvironmentPending(unknown) = imported.resolve(&history) else {
        panic!("a running game cannot select an unknown folder");
    };
    assert_eq!(unknown.reason(), PendingReason::UnknownFolder);
}

#[test]
fn r_cap_3_q_folder__conflicting_observation_is_only_a_suggestion() {
    let mut history = GameVersionHistory::default();
    history
        .observe(Timestamp::from_seconds(9), "live", Some("test"))
        .expect("observation");
    let imported = with_observation(automatic(GameEnvironment::Ptu));
    let FolderAssignment::EnvironmentPending(pending) = imported.resolve(&history) else {
        panic!("the mapped targets disagree");
    };
    assert_eq!(
        pending.reason(),
        PendingReason::Conflict {
            folder: GameEnvironment::Ptu,
            observed: GameEnvironment::Eptu,
        }
    );
    let ready = pending
        .assign_environment(GameEnvironment::TechPreview, &eptu_on_live(), &history)
        .expect("free choice despite the suggestion");
    assert_eq!(ready.channel(), GameEnvironment::TechPreview);
    assert_eq!(ready.environment(), UexEnvironment::Ptu);
    assert_eq!(
        ready.version(),
        VersionAtCapture::Provisional(GameVersion::new("test").expect("label"))
    );
}

#[test]
fn r_cap_3_q_folder__a_fixed_channel_on_an_unknown_path_still_checks_the_observation() {
    let history = patch_gap().expect("observations");
    let evidence = FolderEvidence {
        choice: EnvironmentChoice::Fixed(GameEnvironment::Ptu),
        ..FolderEvidence::default()
    };
    let FolderAssignment::EnvironmentPending(pending) =
        with_observation(evidence).resolve(&history)
    else {
        panic!("a conflicting fixed channel needs a choice");
    };
    assert_eq!(
        pending.reason(),
        PendingReason::Conflict {
            folder: GameEnvironment::Ptu,
            observed: GameEnvironment::Eptu,
        }
    );
}

#[test]
fn r_cap_3_q_folder__neither_assignment_route_confirms_an_imported_file_time() {
    let image = origin(FileArrival::Imported);
    let mut history = GameVersionHistory::default();
    history
        .observe(CAPTURED, "live", None)
        .expect("observation");
    let mapping = EnvironmentMapping::default();
    for evidence in [FolderEvidence::default(), automatic(GameEnvironment::Live)] {
        let imported = ImportedCapture::from_folder(image, evidence, &mapping);
        let ready = match imported.resolve(&history) {
            FolderAssignment::Imported(_) => panic!("versions are available"),
            FolderAssignment::EnvironmentPending(pending) => pending
                .assign_environment(GameEnvironment::Live, &mapping, &history)
                .expect("selection"),
            FolderAssignment::Ready(ready) => ready,
        };
        assert_eq!(ready.origin(), image);
        assert_eq!(
            ready.version(),
            VersionAtCapture::Uncertain {
                version: GameVersion::new("live").expect("label"),
                alternative: None,
            }
        );
    }
}

#[test]
fn preview_matches_the_import_decision_without_an_image() {
    let path = automatic(GameEnvironment::Ptu);
    let mapping = eptu_on_live();
    for evidence in [
        FolderEvidence::default(),
        path,
        FolderEvidence {
            choice: EnvironmentChoice::Fixed(GameEnvironment::Eptu),
            ..path
        },
        FolderEvidence {
            choice: EnvironmentChoice::AskEveryImage,
            ..path
        },
        FolderEvidence {
            observed_at_capture: Some(GameEnvironment::Eptu),
            ..path
        },
    ] {
        let imported = ImportedCapture::from_folder(watched(), evidence, &mapping);
        assert_eq!(evidence.preview(&mapping), imported.assignment());
    }
}
