// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Waiting images through the application queue.

use super::refresh;
use tallyline_capture::api::model::{
    CaptureOrigin, CaptureTime, CaptureTimeSettings, EnvironmentSource, FileArrival,
    FolderAssignment, FolderEvidence, ImportedCapture, LocalResolution, PendingReason,
};
use tallyline_game::api::model::{
    EnvironmentMapping, GameEnvironment, GameVersion, VersionAtCapture,
};
use tallyline_reference_data::api::model::{Endpoint, ReferenceDataRefreshed};
use tallyline_shared_kernel::api::model::{CaptureId, Timestamp, UexEnvironment};
use tallyline_workflows::api::CaptureQueue;

const FIRST: CaptureId = CaptureId::from_sha256([1; 32]);
const SECOND: CaptureId = CaptureId::from_sha256([2; 32]);

fn image(id: CaptureId, channel: Option<GameEnvironment>) -> ImportedCapture {
    let captured = Timestamp::from_millis(20);
    let time = CaptureTime::from_resolution(
        Some(LocalResolution::Unique(captured)),
        captured,
        FileArrival::Imported,
        CaptureTimeSettings::default(),
    );
    ImportedCapture::from_folder(
        CaptureOrigin { id, time },
        FolderEvidence {
            from_path: channel,
            ..FolderEvidence::default()
        },
        &EnvironmentMapping::default(),
    )
}

#[test]
fn only_a_successful_version_pair_resumes_waiting_images_in_admission_order() {
    let mut queue = CaptureQueue::default();
    queue.admit(image(SECOND, Some(GameEnvironment::Ptu)));
    queue.admit(image(FIRST, None));
    queue.admit(image(FIRST, Some(GameEnvironment::Live)));
    queue
        .observe(&ReferenceDataRefreshed {
            endpoint: Endpoint::Commodities,
            fetched_at: Timestamp::from_millis(10),
            game_versions: None,
        })
        .expect("unrelated refresh");
    assert_eq!(queue.entries().len(), 2);
    assert!(
        queue
            .entries()
            .all(|entry| matches!(entry, FolderAssignment::Imported(_)))
    );
    assert!(
        queue
            .assign(FIRST, GameEnvironment::Live, &EnvironmentMapping::default())
            .is_err()
    );

    queue
        .observe(&refresh(20, "4.9", None))
        .expect("first pair");
    let mut entries = queue.entries();
    let Some(FolderAssignment::Ready(ready)) = entries.next() else {
        panic!("PTU can start recognition");
    };
    assert_eq!(ready.origin().id, SECOND);
    assert_eq!(ready.version(), VersionAtCapture::Unknown);
    let Some(FolderAssignment::EnvironmentPending(pending)) = entries.next() else {
        panic!("the original folder needs a choice");
    };
    assert_eq!(pending.origin().id, FIRST);
    assert_eq!(pending.reason(), PendingReason::UnknownFolder);
}

#[test]
fn selection_binds_one_pending_image_once_and_keeps_its_original_capture_time() {
    let mut queue = CaptureQueue::default();
    queue
        .observe(&refresh(20, "4.9", Some("test")))
        .expect("pair");
    queue.admit(image(FIRST, None));
    let mapping =
        EnvironmentMapping::default().with_environment(GameEnvironment::Eptu, UexEnvironment::Live);
    assert!(
        queue
            .assign(SECOND, GameEnvironment::Live, &mapping)
            .is_err()
    );
    queue.admit(image(SECOND, None));
    queue
        .assign(FIRST, GameEnvironment::Eptu, &mapping)
        .expect("one choice");
    assert!(queue.assign(FIRST, GameEnvironment::Ptu, &mapping).is_err());
    queue.admit(image(FIRST, None));
    assert!(queue.observe(&refresh(19, "other", None)).is_err());
    queue.observe(&refresh(40, "5.0", None)).expect("new patch");
    let mut entries = queue.entries();
    let Some(FolderAssignment::Ready(ready)) = entries.next() else {
        panic!("choice survives refresh");
    };
    assert_eq!(ready.source(), EnvironmentSource::User);
    assert_eq!(ready.channel(), GameEnvironment::Eptu);
    assert_eq!(ready.environment(), UexEnvironment::Live);
    assert_eq!(
        ready.version(),
        VersionAtCapture::Certain(GameVersion::new("4.9").expect("label"))
    );
    assert!(matches!(
        entries.next(),
        Some(FolderAssignment::EnvironmentPending(_))
    ));
}

#[test]
fn r_cap_3_q_folder__pending_images_wrap_until_the_channel_is_confirmed() {
    let mut queue = CaptureQueue::default();
    queue.admit(image(FIRST, Some(GameEnvironment::Live)));
    queue.admit(image(SECOND, None));
    queue.admit(image(SECOND, None));
    assert_eq!(queue.pending_image_count(), 0);
    assert_eq!(queue.next_pending_image_index(0), None);

    queue
        .observe(&refresh(20, "4.9", Some("test")))
        .expect("first pair");
    assert_eq!(queue.pending_image_count(), 1);
    assert_eq!(queue.next_pending_image_index(0), Some(1));
    assert_eq!(queue.next_pending_image_index(1), None);

    let third = CaptureId::from_sha256([3; 32]);
    let fourth = CaptureId::from_sha256([4; 32]);
    queue.admit(image(third, Some(GameEnvironment::Ptu)));
    queue.admit(image(fourth, None));
    queue.admit(image(FIRST, None));
    let prepare = || {
        queue.prepare_assignment(
            SECOND,
            GameEnvironment::Live,
            &EnvironmentMapping::default(),
        )
    };
    let choice = prepare().expect("first choice");
    let stale = prepare().expect("same pending origin");
    assert_eq!(queue.pending_image_count(), 2);
    assert_eq!(queue.next_pending_image_index(1), Some(3));
    assert_eq!(queue.next_pending_image_index(3), Some(1));

    queue.confirm_assignment(choice).expect("confirmed choice");
    assert!(queue.confirm_assignment(stale).is_err());
    queue.admit(image(SECOND, None));
    assert_eq!(queue.pending_image_count(), 1);
    assert_eq!(queue.next_pending_image_index(0), Some(3));
    assert_eq!(queue.next_pending_image_index(3), None);
    queue
        .assign(fourth, GameEnvironment::Ptu, &EnvironmentMapping::default())
        .expect("last outstanding image");
    assert_eq!(queue.pending_image_count(), 0);
    assert_eq!(queue.next_pending_image_index(3), None);
}

#[test]
fn committed_sources_leave_other_images_and_pending_choices_in_order() {
    let third = CaptureId::from_sha256([3; 32]);
    let fourth = CaptureId::from_sha256([4; 32]);
    let mut queue = CaptureQueue::default();
    queue
        .observe(&super::refresh(20, "4.9", Some("test")))
        .expect("pair");
    queue.admit(image(FIRST, Some(GameEnvironment::Live)));
    queue.admit(image(SECOND, None));
    queue.admit(image(third, Some(GameEnvironment::Live)));
    let choice = queue
        .prepare_assignment(
            SECOND,
            GameEnvironment::Live,
            &EnvironmentMapping::default(),
        )
        .expect("choice before saving");
    queue.admit(image(fourth, None));

    queue.remove_committed(&[third, FIRST]);
    assert_eq!(queue.entries().len(), 2);
    assert_eq!(queue.position(FIRST), None);
    assert_eq!(queue.position(SECOND), Some(0));
    assert_eq!(queue.position(third), None);
    assert_eq!(queue.position(fourth), Some(1));
    assert_eq!(queue.pending_image_count(), 2);
    assert_eq!(queue.next_pending_image_index(1), Some(0));
    queue
        .confirm_assignment(choice)
        .expect("same pending image");
    assert_eq!(queue.pending_image_count(), 1);
    assert_eq!(queue.next_pending_image_index(0), Some(1));
    let Some(FolderAssignment::Ready(ready)) = queue.entries().next() else {
        panic!("channel selection must survive the position change");
    };
    assert_eq!(ready.origin().id, SECOND);
    assert_eq!(
        ready.version(),
        VersionAtCapture::Certain(GameVersion::new("4.9").expect("label"))
    );
}
