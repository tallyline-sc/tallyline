// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Atomic manual worker receipts through real SQLite persistence.

#[path = "support/manual_terminal.rs"]
mod manual_terminal;

#[path = "support/test_directory.rs"]
mod test_directory;

use std::process::ExitCode;
use std::sync::mpsc;
use std::time::Duration;
use tallyline_adapter_files::api::StorageLayout;
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_game::api::model::{EnvironmentMapping, GameEnvironment};
use tallyline_reference_data::api::model::{
    CachedReference, EndpointData, GameVersions, PricePrior, PriorProvenance, PriorValues,
    TerminalPriors, UexEnvironment,
};
use tallyline_reference_data::api::{ReferenceApplication, ReferenceDataCache};
use tallyline_reporting::api::model::{Report, ReportId, ReportKey, RowId};
use tallyline_reporting::api::{ManualEdit, ReportRepository, RepositoryError};
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::{CommodityId, TerminalId, Timestamp, TradeSide};
use tallyline_ui::api::model::{BackgroundEvent, ManualCommand, ManualEditRequestId};
use test_directory::TestDirectory;

struct Fixed;
impl Clock for Fixed {
    fn now(&self) -> Timestamp {
        Timestamp::from_seconds(1000)
    }
}
struct Cache;
impl ReferenceDataCache for Cache {
    type Error = Box<dyn std::error::Error>;
    fn load(&mut self) -> Result<Vec<CachedReference>, Self::Error> {
        Ok(vec![CachedReference::new(
            Timestamp::from_seconds(900),
            EndpointData::TerminalPriors(TerminalPriors::new(
                TerminalId(11),
                vec![PricePrior::new(
                    CommodityId(42),
                    TradeSide::Buy,
                    PriorValues {
                        price: "100".parse()?,
                        stock: "0".parse()?,
                        status: std::num::NonZeroU8::new(3),
                        container_sizes: vec![],
                    },
                    PriorProvenance {
                        game_version: "4.10.2".to_owned(),
                        modified_at: Timestamp::from_seconds(900),
                    },
                )?],
            )?),
        )])
    }
    fn replace(&mut self, _: &CachedReference) -> Result<(), Self::Error> {
        Ok(())
    }
}

fn create_and_edit(
    mut cache: SqliteReferenceCache,
    commands: &mpsc::SyncSender<ManualCommand>,
    events: &mpsc::Receiver<BackgroundEvent>,
) -> Result<Report, Box<dyn std::error::Error>> {
    cache.replace(&manual_terminal::reference())?;
    cache.replace(&CachedReference::new(
        Timestamp::from_seconds(900),
        EndpointData::GameVersions(GameVersions {
            live: "4.10.2".to_owned(),
            ptu: None,
        }),
    ))?;
    for entry in Cache.load()? {
        cache.replace(&entry)?;
    }
    let snapshot = ReferenceApplication::load(cache, Fixed)?.snapshot(UexEnvironment::Live);
    commands.send(ManualCommand::Create {
        key: ReportKey::new(TerminalId(11), TradeSide::Buy, GameEnvironment::Live)?,
        snapshot: snapshot.clone(),
    })?;
    let BackgroundEvent::ReportsLoaded {
        reports,
        selected: Some(id),
    } = events.recv_timeout(Duration::from_secs(10))?
    else {
        return Err("expected the new draft".into());
    };
    let [draft] = reports.as_slice() else {
        return Err("expected one draft".into());
    };
    assert_eq!(draft.id(), id);
    assert_eq!(draft.game_version(), Some("4.10.2"));
    let [row] = draft.rows() else {
        return Err("expected one prior".into());
    };
    assert!(row.price().is_none());
    let price = "9007199254740993.125";
    commands.send(ManualCommand::Edit {
        request: ManualEditRequestId(1),
        id,
        expected: draft.version(),
        edits: vec![ManualEdit::Price(row.id(), Some(price.parse()?))],
        snapshot,
    })?;
    let committed = receipt(events, 1, id, draft.version())??;
    let [edited] = committed.rows() else {
        return Err("expected exactly one committed row".into());
    };
    assert_eq!(edited.id(), row.id());
    assert_eq!(edited.price().ok_or("missing price")?.to_string(), price);
    Ok(committed)
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_vlm_12_q_optionality__portable_start_and_manual_prices_need_no_ai()
-> Result<(), Box<dyn std::error::Error>> {
    let directory = TestDirectory::new()?;
    let layout = StorageLayout::portable(&directory.0);
    let mut saved = None;
    for restart in [false, true] {
        let mut output = Vec::new();
        let exit = tallyline_app::api::enter_application(
            [],
            tallyline_app::api::compiled_build_information(),
            &mut output,
            |_| {
                assert!(layout.self_test().is_empty());
                let prepared = tallyline_app::api::initialise_storage(&layout, &Fixed)?;
                assert!(prepared.settings.load()?.errors.is_empty());
                let (commands, incoming) = mpsc::sync_channel(1);
                let (outgoing, events) = mpsc::sync_channel(4);
                let worker = tallyline_app::api::ManualWorker::start_local(
                    &layout,
                    Fixed,
                    incoming,
                    outgoing,
                    || (),
                )?;
                let BackgroundEvent::ReportsLoaded {
                    reports,
                    selected: None,
                } = events.recv_timeout(Duration::from_secs(10))?
                else {
                    return Err("expected the local drafts".into());
                };
                if restart {
                    assert_eq!(reports, [saved.take().ok_or("missing prior commit")?]);
                } else {
                    assert!(reports.is_empty());
                    saved = Some(create_and_edit(prepared.cache, &commands, &events)?);
                }
                worker.finish()?;
                Ok(ExitCode::SUCCESS)
            },
        )?;
        assert_eq!(exit, ExitCode::SUCCESS);
        assert!(output.is_empty());
        assert_eq!(saved.is_none(), restart);
    }
    Ok(())
}

fn prepare(
    name: &str,
) -> Result<(std::path::PathBuf, SqliteReferenceCache, Report), Box<dyn std::error::Error>> {
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("{name}-{}.db", std::process::id()));
    let mut store = SqliteReferenceCache::open(&path)?;
    let key = ReportKey::new(TerminalId(11), TradeSide::Buy, GameEnvironment::Live)?;
    let mut report = store.create_manual(key, Timestamp::from_seconds(1000), Some("4.10.2"))?;
    report.add_commodity(CommodityId(42))?;
    report.add_commodity(CommodityId(43))?;
    store.save_draft(&report, 0)?;
    Ok((path, store, report))
}

fn command(
    report: &Report,
    request: u64,
    edits: Vec<ManualEdit>,
) -> Result<ManualCommand, Box<dyn std::error::Error>> {
    Ok(ManualCommand::Edit {
        request: ManualEditRequestId(request),
        id: report.id(),
        expected: report.version(),
        edits,
        snapshot: ReferenceApplication::load(Cache, Fixed)?.snapshot(UexEnvironment::Live),
    })
}
fn receipt(
    events: &mpsc::Receiver<BackgroundEvent>,
    request: u64,
    id: ReportId,
    expected: u64,
) -> Result<Result<Report, RepositoryError>, Box<dyn std::error::Error>> {
    let BackgroundEvent::ReportEditFinished {
        request: actual,
        id: actual_id,
        expected: actual_version,
        result,
    } = events.recv_timeout(Duration::from_secs(10))?
    else {
        return Err("expected a bound manual edit receipt".into());
    };
    assert_eq!(actual, ManualEditRequestId(request));
    assert_eq!(actual_id, id);
    assert_eq!(actual_version, expected);
    Ok(result.map(|report| *report))
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_man_2_r_man_3_r_nf_11__worker_publishes_one_bound_atomic_batch_and_reopens_exact_values() {
    let (path, store, before) = prepare("tallyline-batch-worker").unwrap();
    let (commands, incoming) = mpsc::sync_channel(1);
    let (outgoing, events) = mpsc::sync_channel(4);
    let worker = tallyline_app::api::ManualWorker::start(
        store,
        Fixed,
        incoming,
        outgoing,
        || Ok(EnvironmentMapping::default()),
        || (),
    )
    .unwrap();
    assert!(matches!(
        events.recv_timeout(Duration::from_secs(10)).unwrap(),
        BackgroundEvent::ReportsLoaded { selected: None, .. }
    ));
    commands
        .send(
            command(
                &before,
                1,
                vec![
                    ManualEdit::Price(
                        before.rows()[1].id(),
                        Some("12345678901234567890.125".parse().unwrap()),
                    ),
                    ManualEdit::TakeOver(before.rows()[0].id()),
                ],
            )
            .unwrap(),
        )
        .unwrap();
    let committed = receipt(&events, 1, before.id(), before.version())
        .unwrap()
        .unwrap();
    assert_eq!(committed.rows()[0].price().unwrap().to_string(), "100");
    assert_eq!(
        committed.rows()[1].price().unwrap().to_string(),
        "12345678901234567890.125"
    );
    assert!(events.try_recv().is_err());
    worker.finish().unwrap();
    let mut reopened = SqliteReferenceCache::open(&path).unwrap();
    assert_eq!(
        reopened.load_draft(committed.id()).unwrap(),
        Some(committed)
    );
    drop(reopened);
    std::fs::remove_file(path).unwrap();
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_man_2_r_nf_11__worker_binds_validation_and_stale_refusals_without_persisting_partial_edits() {
    let (path, store, before) = prepare("tallyline-batch-worker-refusal").unwrap();
    let (commands, incoming) = mpsc::sync_channel(1);
    let (outgoing, events) = mpsc::sync_channel(4);
    let worker = tallyline_app::api::ManualWorker::start(
        store,
        Fixed,
        incoming,
        outgoing,
        || Ok(EnvironmentMapping::default()),
        || (),
    )
    .unwrap();
    events.recv_timeout(Duration::from_secs(10)).unwrap();
    commands
        .send(
            command(
                &before,
                1,
                vec![
                    ManualEdit::Price(before.rows()[0].id(), Some("200".parse().unwrap())),
                    ManualEdit::Stock(RowId(99), Some("1".parse().unwrap())),
                ],
            )
            .unwrap(),
        )
        .unwrap();
    assert_eq!(
        receipt(&events, 1, before.id(), before.version()).unwrap(),
        Err(RepositoryError::Invalid)
    );
    let mut stale = command(
        &before,
        2,
        vec![ManualEdit::TakeOver(before.rows()[0].id())],
    )
    .unwrap();
    let ManualCommand::Edit { expected, .. } = &mut stale else {
        panic!("expected an edit");
    };
    *expected = 0;
    commands.send(stale).unwrap();
    assert_eq!(
        receipt(&events, 2, before.id(), 0).unwrap(),
        Err(RepositoryError::Conflict)
    );
    worker.finish().unwrap();
    let mut reopened = SqliteReferenceCache::open(&path).unwrap();
    assert_eq!(reopened.load_draft(before.id()).unwrap(), Some(before));
    drop(reopened);
    std::fs::remove_file(path).unwrap();
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_man_2_r_ui_16__mapping_failures_keep_the_exact_edit_request_binding() {
    let (path, store, report) = prepare("tallyline-batch-worker-mapping").unwrap();
    let (commands, incoming) = mpsc::sync_channel(1);
    let (outgoing, events) = mpsc::sync_channel(4);
    let worker = tallyline_app::api::ManualWorker::start(
        store,
        Fixed,
        incoming,
        outgoing,
        || Err(std::io::Error::other("mapping unavailable")),
        || (),
    )
    .unwrap();
    events.recv_timeout(Duration::from_secs(10)).unwrap();
    commands
        .send(
            command(
                &report,
                7,
                vec![ManualEdit::TakeOver(report.rows()[0].id())],
            )
            .unwrap(),
        )
        .unwrap();
    assert_eq!(
        receipt(&events, 7, report.id(), report.version()).unwrap(),
        Err(RepositoryError::Unavailable)
    );
    worker.finish().unwrap();
    std::fs::remove_file(path).unwrap();
}
