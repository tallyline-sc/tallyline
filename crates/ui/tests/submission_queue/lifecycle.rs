// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Drawn lifecycle values and exact manual actions come only from committed projections.

#[path = "withdrawal.rs"]
mod withdrawal;

use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use tallyline_shared_kernel::api::model::{CommodityId, SubmissionMode, TerminalId, Timestamp};
use tallyline_submission::api::model::{
    LifecycleReadClaim, LifecycleRefresh, PayloadHash, RowEditability, SubmissionLifecycle,
    SubmissionResult, UexLifecycleObservation, UexReportStatus, VerifiedUexReport,
};
use tallyline_ui::api::Catalogue;
use tallyline_ui::api::model::{QueueCommand, SubmissionQueue, WithdrawalSnapshot};

fn editable(id: u64) -> Option<(LifecycleReadClaim, SubmissionLifecycle)> {
    let queued = super::queued(id, SubmissionMode::Production)?;
    let proof = VerifiedUexReport::from_lookup_at(
        81,
        TerminalId(89),
        CommodityId(7),
        Timestamp::from_seconds(100),
        queued.request(),
        Timestamp::from_seconds(100),
    )
    .ok()?;
    let accepted = queued
        .begin(Timestamp::from_seconds(110), PayloadHash::new([1; 32]))
        .ok()?
        .complete(
            SubmissionResult::ProductionSucceeded(vec![proof.clone()]),
            Timestamp::from_seconds(115),
        )
        .ok()?;
    let claim = SubmissionLifecycle::try_from_job(&accepted)
        .ok()?
        .claim(LifecycleRefresh::Manual, Timestamp::from_seconds(120))
        .ok()??;
    let ledger = claim
        .observed(&[UexLifecycleObservation::new(
            proof,
            UexReportStatus::Pending,
            RowEditability::Editable,
            Timestamp::from_seconds(125),
        )])
        .ok()?;
    Some((claim, ledger))
}

type QueueHarness = Harness<'static, (SubmissionQueue, Vec<QueueCommand>)>;

fn drawn(state: SubmissionQueue, catalogue: Catalogue) -> std::io::Result<QueueHarness> {
    let mut fonts = Some(super::font_files()?);
    Ok(Harness::builder()
        .with_size(egui::vec2(1000.0, 1000.0))
        .build_ui_state(
            move |ui, state: &mut (SubmissionQueue, Vec<QueueCommand>)| {
                if let Some(fonts) = fonts.take() {
                    tallyline_ui::api::configure_fonts(ui.ctx(), fonts);
                }
                if let Some(command) = tallyline_ui::api::show_submission_queue(
                    ui,
                    &mut state.0,
                    &catalogue,
                    tallyline_egui::Theme::Light,
                ) {
                    state.1.push(command);
                }
            },
            (state, Vec::new()),
        ))
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_ui_16__committed_lifecycle_is_drawn_and_manual_refresh_binds_both_versions_and_account_interval()
 {
    let (claim, ledger) = self::editable(1).expect("committed editable evidence");
    let accepted = ledger.source();
    let mut state = SubmissionQueue::default();
    state.received(vec![accepted.clone()]);
    state.received_schedule_time(Timestamp::from_seconds(179));
    assert!(state.received_lifecycle(ledger.clone()));
    assert!(!state.can_refresh_lifecycle(accepted.id()));
    assert!(!state.received_lifecycle(claim.lifecycle().clone()));
    assert_eq!(state.lifecycle(accepted.id()), Some(&ledger));
    state.received_schedule_time(Timestamp::from_seconds(180));
    assert!(
        !state.can_refresh_lifecycle(accepted.id()),
        "history without current account authority cannot enable refresh"
    );
    state.received_lifecycle_account(Some("different-account".to_owned()));
    assert!(!state.can_refresh_lifecycle(accepted.id()));
    state.received_lifecycle_account(Some("test-account".to_owned()));
    assert!(state.can_refresh_lifecycle(accepted.id()));
    let mut harness =
        self::drawn(state, Catalogue::english().expect("English messages")).expect("draw queue");
    harness.run();
    harness.get_by_label("UEX: pending");
    harness.get_by_label("Observed: 1970-01-01 00:01:40 UTC · 1 row · 1 attempt");
    assert!(harness.query_by_label("Cancel submission 1").is_none());
    harness.get_by_label("Editable at UEX");
    harness.get_by_label("Refresh lifecycle 1").click();
    harness.run();
    assert_eq!(
        harness.state().1,
        vec![QueueCommand::RefreshLifecycle {
            id: accepted.id(),
            expected_revision: accepted.revision(),
            expected_lifecycle: Some(ledger.revision())
        }]
    );
    assert!(!harness.state().0.can_refresh_lifecycle(accepted.id()));
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_sub_9_r_ui_16__append_only_source_rebinding_preserves_final_evidence_and_exposes_new_verified_targets()
 {
    use tallyline_submission::api::model::{
        StoredSubmissionLifecycle, SubmissionCommand, SubmissionResolutionAction,
    };
    let partial =
        super::partial_resolution::partial_with_result(SubmissionResult::Partial(Vec::new()))
            .unwrap();
    let request = partial.request();
    let proofs = [7, 8]
        .into_iter()
        .enumerate()
        .map(|(index, commodity)| {
            VerifiedUexReport::from_lookup_at(
                81 + u64::try_from(index).unwrap(),
                TerminalId(89),
                CommodityId(commodity),
                Timestamp::from_seconds(100),
                request,
                Timestamp::from_seconds(100),
            )
            .unwrap()
        })
        .collect::<Vec<_>>();
    let first = partial
        .apply(SubmissionCommand::ResolveDelivery(
            SubmissionResolutionAction::Verified {
                receipts: vec![proofs[0].clone()],
                at: Timestamp::from_seconds(121),
            },
        ))
        .unwrap()
        .into_state();
    let claim = SubmissionLifecycle::try_from_job(&first)
        .unwrap()
        .claim(LifecycleRefresh::Manual, Timestamp::from_seconds(122))
        .unwrap()
        .unwrap();
    let ledger = claim
        .observed(&[UexLifecycleObservation::new(
            proofs[0].clone(),
            UexReportStatus::Declined,
            RowEditability::NotEditable,
            Timestamp::from_seconds(123),
        )])
        .unwrap();
    let second = first
        .apply(SubmissionCommand::ResolveDelivery(
            SubmissionResolutionAction::Verified {
                receipts: vec![proofs[1].clone()],
                at: Timestamp::from_seconds(150),
            },
        ))
        .unwrap()
        .into_state();
    let rebound = SubmissionLifecycle::reconstitute(
        &SubmissionLifecycle::try_from_job(&second).unwrap(),
        StoredSubmissionLifecycle {
            revision: ledger.revision(),
            admitted_at: ledger.admitted_at(),
            manual_admitted_at: ledger.manual_admitted_at(),
            observations: ledger.observations().to_vec(),
            row_admissions: ledger.row_admissions().collect(),
        },
    )
    .unwrap();
    let mut state = SubmissionQueue::default();
    state.received(vec![first]);
    state.received_lifecycle_account(Some("test-account".to_owned()));
    state.received_schedule_time(Timestamp::from_seconds(182));
    assert!(state.received_lifecycle(ledger.clone()));
    assert!(!state.can_refresh_lifecycle(partial.id()));
    state.received(vec![second.clone()]);
    assert!(
        state.received_lifecycle(rebound.clone()),
        "same ledger revision with validated append-only source growth must preserve its committed evidence"
    );
    assert_eq!(
        state.lifecycle(partial.id()).unwrap().observations(),
        ledger.observations()
    );
    assert!(state.can_refresh_lifecycle(partial.id()));
    assert!(state.request_lifecycle_refresh(partial.id()));
    assert_eq!(
        state.take_command(),
        Some(QueueCommand::RefreshLifecycle {
            id: partial.id(),
            expected_revision: second.revision(),
            expected_lifecycle: Some(rebound.revision())
        })
    );
    assert!(!state.received_lifecycle(ledger));
}

fn available_withdrawal(ledger: &SubmissionLifecycle) -> SubmissionQueue {
    let job = ledger.source();
    let mut state = SubmissionQueue::default();
    state.received(vec![job.clone()]);
    state.received_schedule_time(Timestamp::from_seconds(180));
    state.received_lifecycle_account(Some(job.request().header().account.clone()));
    state.received_withdrawals(WithdrawalSnapshot {
        session: Some(5),
        ..Default::default()
    });
    assert!(state.received_lifecycle(ledger.clone()));
    state
}

#[test]
fn the_queue_respects_scrolling_away_from_a_focused_action()
-> Result<(), Box<dyn std::error::Error>> {
    let (_, ledger) = self::editable(9).ok_or("committed editable evidence")?;
    let mut state = self::available_withdrawal(&ledger);
    state.received(
        (10..14)
            .map(|id| super::queued(id, SubmissionMode::DryRun))
            .collect::<Option<Vec<_>>>()
            .ok_or("queued jobs")?,
    );
    let mut harness = super::scaled::draw(
        state,
        Catalogue::english()?,
        tallyline_egui::Theme::Light,
        2.0,
    )?;
    let label = "Withdraw row 1 from submission 9 at UEX";
    harness.get_by_label(label).focus();
    harness.run();
    let screen = harness.ctx.content_rect();
    assert!(screen.contains_rect(harness.get_by_label(label).rect()));
    harness.hover_at(screen.center());
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, screen.height() * 2.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: egui::Modifiers::NONE,
    });
    for _ in 0..60 {
        harness.step();
    }
    for _ in 0..2 {
        let target = harness.get_by_label(label);
        assert!(target.is_focused());
        assert!(!screen.intersects(target.rect()));
        assert!(harness.state().1.is_empty());
        harness.step();
    }
    Ok(())
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_sub_10_r_ui_17a_q_tree__the_focused_row_survives_a_passive_queue_update() {
    let (_, ledger) = self::editable(9).expect("committed editable evidence");
    let job = ledger.source();
    let german = withdrawal::german_row("queue-withdraw-row").expect("translated withdrawal");
    for theme in [
        tallyline_egui::Theme::Light,
        tallyline_egui::Theme::Dark,
        tallyline_egui::Theme::HighContrast,
    ] {
        for (catalogue, label) in [
            (
                Catalogue::english().unwrap(),
                "Withdraw row 1 from submission 9 at UEX",
            ),
            (Catalogue::german().unwrap(), german.as_str()),
        ] {
            for zoom in [1.0, 2.0] {
                let state = self::available_withdrawal(&ledger);
                let mut harness =
                    super::scaled::draw(state, catalogue.clone(), theme, zoom).expect("draw queue");
                harness.run();
                harness
                    .get_by_role_and_label(egui::Role::Button, label)
                    .focus();
                harness.run();
                let focused = harness.get_by_role_and_label(egui::Role::Button, label);
                assert!(focused.is_focused());
                super::scaled::focus(&harness, label, focused.rect(), theme).unwrap();
                harness.state_mut().0.received(vec![
                    super::queued(10, SubmissionMode::DryRun).expect("new queued job"),
                ]);
                harness.run();
                let button = harness.get_by_role_and_label(egui::Role::Button, label);
                assert!(button.is_focused());
                super::scaled::focus(&harness, label, button.rect(), theme).unwrap();
                assert!(!button.accesskit_node().is_disabled());
                assert!(harness.state().1.is_empty());
                assert!(
                    harness
                        .output()
                        .viewport_output
                        .values()
                        .all(|viewport| viewport.commands.is_empty())
                );
                for _ in 0..2 {
                    harness.key_press(egui::Key::Enter);
                    harness.run();
                    assert_eq!(
                        harness.state().1,
                        [QueueCommand::Withdraw {
                            id: job.id(),
                            expected_revision: job.revision(),
                            selection: tallyline_submission::api::model::WithdrawalSelection {
                                row: ledger.receipts()[0].row(),
                                lifecycle_revision: ledger.revision(),
                                withdrawal_revision: None,
                            },
                            session: 5,
                        }]
                    );
                }
            }
        }
    }
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_4_r_ui_16__consolidation_overrides_a_conflicting_editable_flag() {
    let (claim, before) = self::editable(1).expect("committed editable evidence");
    let finalised = claim
        .observed(&[UexLifecycleObservation::new(
            before.receipts()[0].clone(),
            UexReportStatus::Consolidated,
            RowEditability::Editable,
            Timestamp::from_seconds(125),
        )])
        .expect("record both reported values");
    let mut state = SubmissionQueue::default();
    state.received(vec![finalised.source().clone()]);
    state.received_lifecycle_account(Some(finalised.source().request().header().account.clone()));
    state.received_schedule_time(Timestamp::from_seconds(180));
    state.received_withdrawals(WithdrawalSnapshot {
        session: Some(5),
        ..Default::default()
    });
    assert!(state.received_lifecycle(finalised));
    let mut harness =
        self::drawn(state, Catalogue::english().expect("English messages")).expect("draw queue");
    harness.run();
    harness.get_by_label("UEX: consolidated · final");
    assert!(harness.query_by_label("Editable at UEX").is_none());
    assert!(
        harness
            .query_by_label("Withdraw row 1 from submission 1 at UEX")
            .is_none()
    );
    assert!(harness.state().1.is_empty());
}
