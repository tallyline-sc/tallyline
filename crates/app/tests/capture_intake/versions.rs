// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Version freshness at the serial image worker and reference worker boundary.

use super::{Local, Register, TestDirectory, WAIT, image, image_with_sample, intake_source, scan};
use std::io;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
    mpsc::{self, Receiver, SyncSender},
};
use std::time::Duration;
use tallyline_adapter_storage::api::SqliteReferenceCache;
use tallyline_adapter_uex::api::ReadError;
use tallyline_app::api::{
    AttachmentWorker, CaptureFileRegister, ReferenceWorker, ReleaseReferenceClient,
    ReleaseReferenceRefresh,
};
use tallyline_reference_data::api::ReferenceDataFetcher;
use tallyline_reference_data::api::model::{Endpoint, EndpointData, GameVersions, TerminalPriors};
use tallyline_shared_kernel::api::Clock;
use tallyline_shared_kernel::api::model::{TerminalId, Timestamp};
use tallyline_ui::api::model::{BackgroundEvent, ImportState};
use tallyline_workflows::api::model::VersionStampMaxAge;

struct Time(Arc<AtomicU64>);

impl Clock for Time {
    fn now(&self) -> Timestamp {
        Timestamp::from_millis(self.0.load(Ordering::Acquire))
    }
}

enum Versions {
    Available,
    Offline(Arc<AtomicBool>),
}

struct PublicReader {
    calls: SyncSender<Endpoint>,
    versions: Versions,
}

impl ReferenceDataFetcher for PublicReader {
    type Error = ReadError;

    async fn fetch(&self, endpoint: Endpoint) -> Result<EndpointData, ReadError> {
        self.calls
            .try_send(endpoint)
            .map_err(|_| ReadError::Transport("probe closed".into()))?;
        if endpoint == Endpoint::GameVersions {
            match &self.versions {
                Versions::Available => {
                    return Ok(EndpointData::GameVersions(GameVersions {
                        live: "4.10.2a".into(),
                        ptu: None,
                    }));
                }
                Versions::Offline(blocked) if blocked.load(Ordering::Acquire) => {
                    return std::future::pending().await;
                }
                Versions::Offline(_) => (),
            }
        }
        Err(ReadError::Transport("offline".into()))
    }

    async fn fetch_terminal_priors(
        &self,
        _: &[TerminalId],
    ) -> Result<Vec<TerminalPriors>, ReadError> {
        Err(ReadError::Transport("unexpected batch".into()))
    }
}

fn next<T>(events: &Receiver<T>) -> io::Result<T> {
    events.recv_timeout(WAIT).map_err(io::Error::other)
}

fn expect_refresh(
    events: &Receiver<BackgroundEvent>,
    observed: &Receiver<Endpoint>,
    at: u64,
) -> io::Result<()> {
    assert!(matches!(
        next(events)?,
        BackgroundEvent::ReferenceRefreshStarted
    ));
    assert_eq!(next(observed)?, Endpoint::GameVersions);
    let BackgroundEvent::GameVersionsObserved(pair) = next(events)? else {
        return Err(io::Error::other("missing observation before image"));
    };
    assert_eq!(pair.fetched_at, Timestamp::from_millis(at));
    assert!(matches!(
        next(events)?,
        BackgroundEvent::ReferenceUpdated { .. }
    ));
    Ok(())
}

struct Online {
    references: ReferenceWorker,
    _commands: SyncSender<tallyline_ui::api::model::ReferenceCommand>,
    events: Receiver<BackgroundEvent>,
    observed: Receiver<Endpoint>,
}

fn online(cache: SqliteReferenceCache, time: &Arc<AtomicU64>) -> io::Result<Online> {
    let (_commands, incoming) = mpsc::sync_channel(1);
    let (send, events) = mpsc::sync_channel(1);
    let (calls, observed) = mpsc::sync_channel(16);
    let references = ReferenceWorker::start(
        cache,
        Time(Arc::clone(time)),
        incoming,
        send,
        move || {
            Ok::<_, ()>(PublicReader {
                calls: calls.clone(),
                versions: Versions::Available,
            })
        },
        || {},
    )?;
    assert!(matches!(
        next(&events)?,
        BackgroundEvent::ReferenceUpdated { .. }
    ));
    for _ in 0..5 {
        assert!(matches!(
            next(&events)?,
            BackgroundEvent::ReferenceRefreshStarted
        ));
        if next(&observed)? == Endpoint::GameVersions {
            assert!(matches!(
                next(&events)?,
                BackgroundEvent::GameVersionsObserved(_)
            ));
        }
        assert!(matches!(
            next(&events)?,
            BackgroundEvent::ReferenceUpdated { .. }
        ));
    }
    Ok(Online {
        references,
        _commands,
        events,
        observed,
    })
}

#[cfg(windows)]
#[test]
fn a_windows_import_after_restart_uses_the_saved_version_limit() -> io::Result<()> {
    use tallyline_adapter_files::api::StorageLayout;
    use tallyline_app::api;
    use tallyline_ui::api::model::{FolderTicket, ImportRequest, ImportSelection};
    use tallyline_workflows::api::SettingsApplication;

    let area = TestDirectory::new()?;
    let layout = StorageLayout::portable(&area.0);
    assert!(layout.self_test().is_empty());
    let root = area.0.join("screenshots");
    std::fs::create_dir(&root)?;
    {
        let start = api::initialise_storage(&layout, &Local)?;
        let mut settings =
            SettingsApplication::new(start.settings.load()?.settings, start.settings);
        settings.change_version_stamp_max_age(VersionStampMaxAge::new(1).unwrap())?;
    }
    let start = api::initialise_storage(&layout, &Local)?;
    let saved = start.settings.load()?.settings.version_stamp_max_age();
    let initial = 7;
    let boundary = initial + 60_000;
    let time = Arc::new(AtomicU64::new(initial));
    let Online {
        mut references,
        _commands,
        events,
        observed,
    } = online(start.cache, &time)?;
    references.set_import_version_age(saved);
    let worker = AttachmentWorker::start(|| {})?;
    let submit = || {
        let request = ImportRequest {
            selection: ImportSelection::One(scan(&root)?.folder),
            mapping: Default::default(),
            ticket: FolderTicket::default(),
        };
        worker.import_session(&layout, Local, request, references.imports())
    };
    image(&root.join("first.png"))?;
    time.store(boundary, Ordering::Release);
    submit()?;
    assert!(matches!(
        next(&events)?,
        BackgroundEvent::CaptureImported(_)
    ));
    assert!(matches!(next(&events)?, BackgroundEvent::FolderScanned(_)));
    assert!(observed.try_recv().is_err());
    image_with_sample(&root.join("second.png"), 71)?;
    time.store(boundary + 1, Ordering::Release);
    submit()?;
    expect_refresh(&events, &observed, boundary + 1)?;
    assert!(matches!(
        next(&events)?,
        BackgroundEvent::CaptureImported(_)
    ));
    assert!(
        matches!(next(&events)?, BackgroundEvent::FolderScanned(summary)
        if (summary.imported, summary.skipped) == (1, 1))
    );
    assert!(observed.try_recv().is_err());
    worker.finish()?;
    references.finish()
}

#[test]
fn the_first_new_image_waits_for_one_observation_before_the_batch_is_versioned() -> io::Result<()> {
    let area = TestDirectory::new()?;
    let root = area.0.join("screenshots");
    std::fs::create_dir(&root)?;
    let database = area.0.join("application.db");
    let store = || SqliteReferenceCache::open(&database).map_err(io::Error::other);
    let initial = 7;
    let time = Arc::new(AtomicU64::new(initial));
    let Online {
        mut references,
        _commands,
        events,
        observed,
    } = online(store()?, &time)?;
    let worker = AttachmentWorker::start(|| {})?;
    let import = |references: &ReferenceWorker| -> io::Result<_> {
        let register = CaptureFileRegister::for_folder(store()?, Local, intake_source());
        worker
            .import_folder(
                scan(&root)?,
                Local,
                register,
                |_| None,
                references.imports(),
            )
            .map_err(|_| io::Error::other("scan failed"))
    };
    image(&root.join("first.png"))?;
    let default_boundary = initial + 30 * 60_000;
    time.store(default_boundary, Ordering::Release);
    let _first = import(&references)?;
    assert!(matches!(
        next(&events)?,
        BackgroundEvent::CaptureImported(_)
    ));
    assert!(matches!(next(&events)?, BackgroundEvent::FolderScanned(_)));
    let refreshed_at = default_boundary + 1;
    time.store(refreshed_at, Ordering::Release);
    let _duplicate = import(&references)?;
    assert!(
        matches!(next(&events)?, BackgroundEvent::FolderScanned(summary) if summary.skipped == 1)
    );
    assert!(observed.try_recv().is_err());
    image_with_sample(&root.join("second.png"), 71)?;
    image_with_sample(&root.join("third.png"), 72)?;
    let _second = import(&references)?;
    expect_refresh(&events, &observed, refreshed_at)?;
    for _ in 0..2 {
        assert!(matches!(
            next(&events)?,
            BackgroundEvent::CaptureImported(_)
        ));
    }
    assert!(
        matches!(next(&events)?, BackgroundEvent::FolderScanned(summary) if (summary.imported, summary.skipped) == (2, 1))
    );
    assert!(observed.try_recv().is_err());
    let tightened = VersionStampMaxAge::new(17).ok_or_else(|| io::Error::other("limit"))?;
    let earlier = references.imports();
    references.set_import_version_age(tightened);
    let longer = Duration::from_secs(18 * 60);
    assert!(earlier.with_limits(longer, WAIT).is_some());
    assert!(references.imports().with_limits(longer, WAIT).is_none());
    image_with_sample(&root.join("fourth.png"), 73)?;
    let boundary = refreshed_at + 17 * 60_000;
    time.store(boundary, Ordering::Release);
    let _equal = import(&references)?;
    assert!(matches!(
        next(&events)?,
        BackgroundEvent::CaptureImported(_)
    ));
    assert!(matches!(next(&events)?, BackgroundEvent::FolderScanned(_)));
    assert!(observed.try_recv().is_err());

    image_with_sample(&root.join("fifth.png"), 74)?;
    time.store(boundary + 1, Ordering::Release);
    let _over = import(&references)?;
    expect_refresh(&events, &observed, boundary + 1)?;
    assert!(matches!(
        next(&events)?,
        BackgroundEvent::CaptureImported(_)
    ));
    assert!(matches!(next(&events)?, BackgroundEvent::FolderScanned(_)));
    assert!(observed.try_recv().is_err());
    worker.finish()?;
    references.finish()
}

#[test]
fn an_offline_batch_retries_only_on_the_next_scan_and_cancel_keeps_the_commit() -> io::Result<()> {
    let area = TestDirectory::new()?;
    let root = area.0.join("screenshots");
    std::fs::create_dir(&root)?;
    image(&root.join("first.png"))?;
    image_with_sample(&root.join("second.png"), 71)?;
    let store = SqliteReferenceCache::open(area.0.join("test.db")).map_err(io::Error::other)?;
    let (_commands, incoming) = mpsc::sync_channel(1);
    let (send, events) = mpsc::sync_channel(1);
    let (calls, observed) = mpsc::sync_channel(16);
    let pending = Arc::new(AtomicBool::new(false));
    let blocked = Arc::clone(&pending);
    let (mut release, owner) = ReleaseReferenceClient::channel();
    let references = ReferenceWorker::start_with_history_and_refresh(
        store,
        Local,
        (incoming, send),
        move || {
            Ok::<_, ()>(PublicReader {
                calls: calls.clone(),
                versions: Versions::Offline(Arc::clone(&blocked)),
            })
        },
        || Ok(Default::default()),
        owner,
        || {},
    )?;
    assert!(matches!(
        next(&events)?,
        BackgroundEvent::ReferenceUpdated { .. }
    ));
    for _ in 0..5 {
        assert!(matches!(
            next(&events)?,
            BackgroundEvent::ReferenceRefreshStarted
        ));
        observed.recv_timeout(WAIT).unwrap();
        assert!(matches!(
            next(&events)?,
            BackgroundEvent::ReferenceUpdated { .. }
        ));
    }
    assert!(
        references
            .imports()
            .with_limits(Duration::from_secs(1801), WAIT)
            .is_none()
    );
    assert!(
        references
            .imports()
            .with_limits(Duration::ZERO, Duration::ZERO)
            .is_none()
    );
    let worker = AttachmentWorker::start(|| {})?;
    let import = || -> io::Result<_> {
        worker
            .import_folder(
                scan(&root)?,
                Local,
                Register::default(),
                |_| None,
                references.imports(),
            )
            .map_err(|_| io::Error::other("scan failed"))
    };
    let _first = import()?;
    assert!(matches!(
        next(&events)?,
        BackgroundEvent::ReferenceRefreshStarted
    ));
    assert_eq!(observed.recv_timeout(WAIT).unwrap(), Endpoint::GameVersions);
    assert!(matches!(
        next(&events)?,
        BackgroundEvent::ReferenceUpdated { .. }
    ));
    for _ in 0..2 {
        assert!(matches!(
            next(&events)?,
            BackgroundEvent::CaptureImported(_)
        ));
    }
    assert!(
        matches!(next(&events)?, BackgroundEvent::FolderScanned(summary) if summary.imported == 2)
    );
    pending.store(true, Ordering::Release);
    let second = import()?;
    assert!(matches!(
        next(&events)?,
        BackgroundEvent::ReferenceRefreshStarted
    ));
    assert_eq!(observed.recv_timeout(WAIT).unwrap(), Endpoint::GameVersions);
    second.cancel();
    let after_cancel = [next(&events)?, next(&events)?, next(&events)?];
    let image = after_cancel
        .iter()
        .position(|event| matches!(event, BackgroundEvent::CaptureImported(_)))
        .unwrap();
    let summary = after_cancel.iter().position(|event| matches!(event,
        BackgroundEvent::FolderScanned(result) if result.state == ImportState::Cancelled && result.imported == 1
    )).unwrap();
    assert!(image < summary);
    assert!(
        after_cancel
            .iter()
            .any(|event| matches!(event, BackgroundEvent::ReferenceUpdated { .. }))
    );
    pending.store(false, Ordering::Release);
    release.begin(TerminalId(89))?;
    let mut remaining = vec![
        Endpoint::Commodities,
        Endpoint::Terminals,
        Endpoint::GameVersions,
        Endpoint::StatusLevels,
        Endpoint::Parameters,
        Endpoint::TerminalPriors(TerminalId(89)),
    ];
    while !remaining.is_empty() {
        assert!(matches!(
            next(&events)?,
            BackgroundEvent::ReferenceRefreshStarted
        ));
        let endpoint = observed.recv_timeout(WAIT).unwrap();
        assert!(remaining.contains(&endpoint));
        remaining.retain(|entry| *entry != endpoint);
        assert!(matches!(
            next(&events)?,
            BackgroundEvent::ReferenceUpdated { .. }
        ));
    }
    let started = std::time::Instant::now();
    while !release.completed()? {
        assert!(started.elapsed() < WAIT);
        std::thread::yield_now();
    }
    assert!(observed.try_recv().is_err());
    worker.finish()?;
    references.finish()
}
