// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Completion of the active transport attempt against locally known evidence.

use super::duplicate_ancestry;
use tallyline_shared_kernel::api::model::{ReleaseVersion, Timestamp};
use tallyline_submission::api::model::{
    JobPhase, PayloadHash, QueueRefusal, SubmissionEventKind, SubmissionHoldReason, SubmissionJob,
    SubmissionPauseReason, SubmissionResult, SubmissionReturn, SubmissionReturnReason,
};

fn sending(id: u64, started: u64) -> Result<SubmissionJob, QueueRefusal> {
    let job = duplicate_ancestry::queued(id, id).ok_or(QueueRefusal::InvalidTransition)?;
    job.begin(Timestamp::from_seconds(started), PayloadHash::new([1; 32]))
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_9_r_sub_11__cooldown_with_recent_uncertainty_returns_for_review()
-> Result<(), QueueRefusal> {
    let previous =
        sending(1, 110)?.complete(SubmissionResult::Unknown, Timestamp::from_seconds(120))?;
    let origin = previous.id();
    let candidate = sending(2, 420)?;
    let observed = Timestamp::from_seconds(421);
    let change = candidate.complete_dispatch(
        SubmissionResult::Held(SubmissionHoldReason::Cooldown),
        observed,
        &[previous],
        None,
    )?;
    assert_eq!(change.expected_revision(), candidate.revision());
    assert_eq!(change.state().phase(), JobPhase::Returned);
    assert_eq!(
        change.state().result(),
        Some(&SubmissionResult::DuplicateEvidence(origin))
    );
    assert_eq!(
        change
            .state()
            .attempts()
            .last()
            .and_then(|attempt| attempt.ended_at()),
        Some(observed)
    );
    assert_eq!(
        change.event().map(|event| event.kind()),
        Some(&SubmissionEventKind::Returned(SubmissionReturn::Response(
            SubmissionReturnReason::PossiblyAlreadyReceived,
        )))
    );
    assert_eq!(candidate.phase(), JobPhase::Sending);
    Ok(())
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_11_r_api_7__only_a_version_refusal_binds_the_active_compiled_release()
-> Result<(), QueueRefusal> {
    let candidate = sending(1, 110)?;
    let observed = Timestamp::from_seconds(130);
    let known = ReleaseVersion::parse("v1.2.0").ok_or(QueueRefusal::InvalidTransition)?;
    for release in [Some(known), None] {
        let reply = SubmissionResult::Paused(SubmissionPauseReason::UpdateRequired);
        let change = candidate.complete_dispatch(reply, observed, &[], release)?;
        assert_eq!(change.state().phase(), JobPhase::Paused);
        assert_eq!(
            change.state().result(),
            Some(&SubmissionResult::VersionLockedOut(release))
        );
        assert!(change.event().is_none());
        assert_eq!(
            change
                .state()
                .can_retry_after_update(ReleaseVersion::parse("v1.2.1")),
            release.is_some()
        );
    }
    for result in [
        SubmissionResult::Paused(SubmissionPauseReason::AppToken),
        SubmissionResult::Held(SubmissionHoldReason::Cooldown),
        SubmissionResult::Unknown,
        SubmissionResult::Partial(Vec::new()),
    ] {
        let change = candidate.complete_dispatch(result.clone(), observed, &[], Some(known))?;
        assert_eq!(change.state().result(), Some(&result));
    }
    Ok(())
}

#[test]
#[expect(
    non_snake_case,
    reason = "Requirement tags use a double underscore separator."
)]
fn r_sub_9__inconsistent_reply_closes_only_the_active_attempt_as_unknown()
-> Result<(), QueueRefusal> {
    let candidate = sending(1, 110)?;
    let observed = Timestamp::from_seconds(130);
    let queued = duplicate_ancestry::queued(2, 2).ok_or(QueueRefusal::InvalidTransition)?;
    for reply in [
        SubmissionResult::DryRunSucceeded,
        SubmissionResult::ProductionAccepted(Vec::new()),
        SubmissionResult::DuplicateEvidence(queued.id()),
        SubmissionResult::VersionLockedOut(ReleaseVersion::parse("v0.1.0")),
    ] {
        let change = candidate.complete_dispatch(reply, observed, &[], None)?;
        assert_eq!(change.expected_revision(), candidate.revision());
        assert_eq!(change.state().phase(), JobPhase::OutcomeUnknown);
        assert_eq!(change.state().result(), Some(&SubmissionResult::Unknown));
        assert_eq!(change.state().attempts().len(), 1);
        assert_eq!(
            change.event().map(|event| event.kind()),
            Some(&SubmissionEventKind::OutcomeUnknown)
        );
        for inactive in [change.state(), &queued] {
            assert!(matches!(
                inactive.complete_dispatch(SubmissionResult::DryRunSucceeded, observed, &[], None),
                Err(QueueRefusal::InvalidTransition)
            ));
        }
    }
    Ok(())
}
