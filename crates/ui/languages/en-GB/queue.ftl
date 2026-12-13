# Submission queue. Introduces a personal decision about receipt of a row.
queue-row_decision = Your decision:

# Submission queue. User marked a row as received. This is not a verified UEX result.
queue-row_decision_received = Received

# Submission queue. User marked a row as not received. This is not a verified UEX result.
queue-row_decision_not_received = Not received

# Submission queue. UEX did not store this row.
queue-row_not_stored = Not stored

# Submission queue. $job identifies the partial submission being copied.
queue-copy_partial = Copy selected rows to a new Draft · { $job }

# Submission queue. Indicates which Draft received the copied rows.
queue-partial_copied = Copied to Draft

# Submission queue. The service accepted this row.
queue-row_accepted = Accepted

# Submission queue. Receipt is known but the individual UEX record is unverified.
queue-row_accepted_unmapped = Accepted · identity unverified

# Submission queue. Receipt is based on the user’s statement without a verified row match.
queue-row_received_user = Received · your decision · no verified identity

# Submission queue. The user recorded non-receipt for this row.
queue-row_not_received_user = Not received · your decision

# Submission queue. First part of a decision action before the row number.
queue-mark_row = Mark row

# Submission queue. Completes the row action for a positive receipt decision.
queue-mark_row_received = received

# Submission queue. Completes the row action for a negative receipt decision.
queue-mark_row_not_received = not received

# Submission queue. Prefix before the position of a Report row.
queue-row = Row

# Submission queue. Label for the traded commodity in a row.
queue-commodity = Commodity

# Submission queue. There is no established link to a UEX record.
queue-row_unmapped = Unmapped

# Submission queue. The individual row was refused.
queue-row_rejected = Rejected

# Submission queue. The row was omitted from transmission.
queue-row_not_sent = Not sent

# Submission queue. Full page title for pending and completed submissions.
queue-title = Submission queue and history

# Submission queue. Empty state before any Reports have been released.
queue-empty = No released submissions.

# Submission queue. Identifies the local Report independently of its submission.
queue-report = Report

# Submission queue. Label for one submission job.
queue-submission = Submission

# Submission queue. A validation request that does not store a live Report.
queue-dry_run = Dry run

# Submission queue. Marks genuine submissions to the live service.
queue-production = Production

# Submission queue. A released Report is waiting to be processed.
queue-queued = Queued

# Submission queue. A request is in progress. Acceptance is not yet known.
queue-sending = Sending

# Submission queue. The submission is held until its blocking condition changes.
queue-held = Held

# Submission queue. UEX validated a dry run without storing a live Report.
queue-test_succeeded = Dry run succeeded

# Submission queue. Report state after a successful submission or receipt decision.
queue-submitted = Submitted

# Submission queue. Some rows were accepted and the others need separate handling.
queue-partial = Partially accepted

# Submission queue. The request may have been processed. Do not imply failure.
queue-unknown = Outcome unknown

# Global submission notice. $job is the local job ID. Ask the user to check whether UEX received it.
queue-unknown_notice = The outcome of submission { $job } is unknown. Check the receipt in the queue.

# Global rejection notice. $job is the local submission ID. The queue holds the technical code.
queue-rejected_review_notice = UEX rejected submission { $job }. Check the error code in the queue.

# Global rejection notice. $job is the local submission ID. The captured game version is obsolete.
queue-rejected_capture_notice = UEX rejected submission { $job }. Make a new observation with a supported game version.

# Global notice button. Hide only the rejection notice for local submission $job.
queue-dismiss_rejection = Dismiss rejection notice for submission { $job }

# Submission queue. The Report needs a new review and release.
queue-returned = Returned to Draft

# Submission queue. The local submission was cancelled.
queue-cancelled = Cancelled

# Submission queue. Plural row-count unit used in queue details.
queue-rows = rows

# Submission queue. Outcome after the user separates ready rows from rows under cooldown.
queue-split_result = Split into two released Reports. Each repeats the normal send checks.

# Submission queue. Explicitly splits a mixed Report so the ready rows can proceed.
queue-split = Send the others now

# Submission queue. Introduces rows that are outside their cooldown period.
queue-split_ready = Rows ready now:

# Submission queue. Introduces rows that cannot be sent yet.
queue-split_cooling = Rows waiting for cooldown:

# Submission queue. Identifies a row in the proposed split.
queue-split_row = Row

# Submission queue. Connects a waiting row to the end of its cooldown.
queue-split_until = until

# Submission queue. Cancels an eligible pending submission.
queue-cancel = Cancel submission

# Submission queue. The selected submission disappeared before the operation.
queue-missing = This submission is no longer available. Refresh the queue.

# Submission queue. Cancellation is not available in the current job state.
queue-cannot_cancel = This submission cannot be cancelled in its current state.

# Submission queue. The displayed revision became stale before the action.
queue-changed = The submission changed. Refresh the queue before trying again.

# Submission queue. Storage failure leaves the last known state on screen.
queue-unavailable = Queue storage is unavailable. The last saved state remains visible.

# Submission queue. A dry run cannot provide production record identifiers.
queue-no_uex_ids = The test created no UEX report IDs.

# Submission queue. Introduces a positively verified service record.
queue-verified_id = Verified UEX report ID:

# Submission queue. Introduces an identifier that has not been verified.
queue-unverified_id = Unverified UEX report ID:

# Submission queue. Unknown receipt blocks automatic resubmission.
queue-no_replay = This request may have arrived. Automatic replay is blocked.

# Submission queue. The connection failed before transmission. Explain automatic backoff and the manual retry.
queue-connect_failure = The connection failed before sending. The queue retries with bounded backoff; Retry now is an explicit action.

# Submission queue. Release was invalidated by a different game version.
queue-version_changed = The game version changed. Review the captured version before releasing the Report again.

# Submission queue. The observation-age decision must be renewed.
queue-age_unconfirmed = Confirm the observation age before releasing the Report again.

# Submission queue. The maximum permitted age was exceeded.
queue-observation_too_old = The observation is too old to release.

# Submission queue. An apparent future timestamp requires a local clock check.
queue-observation_in_future = The observation time is in the future. Review the time and system clock.

# Submission queue. The service rejected the observation timestamp.
queue-invalid_observation_time = UEX refused the observation time. Review it and the system clock before releasing the Report again.

# Submission queue. The current values or evidence need renewed review.
queue-review_required = Current values or evidence need review. Review and release the Report again.

# Submission queue. A final check changed before any request could be dispatched.
queue-preflight_changed = The final checks changed before sending. No request was sent. Review and release the Report again.

# Submission queue. A newly required attachment prevents the current release from proceeding.
queue-screenshot_required = This account requires a confirmed private screenshot. Review the attachment and release the Report again.

# Submission queue. Explicitly retries an eligible job through all current guards.
queue-retry_now = Retry now

# Submission queue. Runs the queue checks again after a hold.
queue-retry_queue = Retry queue now

# Submission queue. A pause is active across affected submissions.
queue-paused = Paused

# Submission queue. Points to the application token setting before retrying.
queue-app_token = App token missing or invalid. Check the token in Settings, then retry now.

# Submission queue. The key passed a separate check after UEX initially reported an error.
queue-key_checked = UEX reported a key error, the key checked out. Retry now.

# Submission queue. Requires validation of the account bound to the release.
queue-reauthenticate = Re-authentication required. Validate the released account in Settings.

# Submission queue. A read-only account check is pending before sending can resume.
queue-account_check_pending = A read-only account check is pending. Sending remains paused.

# Submission queue. The recheck could not run. No permission to send follows from this.
queue-key_check_unavailable = The read-only account recheck is unavailable. Retry now when UEX is reachable.

# Submission queue. A service closure keeps the exact released Report on hold.
queue-acceptance_closed = UEX acceptance is closed. The fixed Report is held for the next check.

# Submission queue. An API change holds the entire queue pending an update or deliberate retry.
queue-api_changed = API changed. The whole queue is held until an app update or retry now.

# Submission queue. Non-processing is known. A retry still runs every send check.
queue-service_unavailable = UEX did not process this request. The queue uses bounded backoff; Retry now repeats all current send checks.

# Submission queue. Introduces the number of saved jobs in the queue.
queue-count = Saved submissions:

# Submission queue. Opens pending work from the summary.
queue-summary_review = Review queue

# Submission queue. Prefix before the earliest known cooldown expiry.
queue-summary_cooldown = Next cooldown ends

# Submission queue. Brief status for an account-related hold.
queue-summary_account = Account check needed

# Submission queue. Brief status for a queue-wide API change.
queue-summary_api = UEX API changed

# Submission queue. Brief status when the token budget is exhausted.
queue-summary_quota = Token quota reached

# Submission queue. The bound account must be authenticated again during this session.
queue-wait_account = Paused: re-authenticate the released account in this session.

# Submission queue. A different account cannot inherit an existing release.
queue-wait_account_changed = Paused: another account is active. Keep pending for the released account or cancel and review.

# Submission queue. The queue processes only one submission at a time.
queue-wait_inflight = Waiting for the current submission to finish.

# Submission queue. Prefix before the time when the cooldown ends.
queue-wait_cooldown = Waiting for cooldown until

# Submission queue. An older queued observation takes precedence for the matching row.
queue-wait_earlier = Waiting for an older queued observation of the same row.

# Submission queue. The full Report waits for enough production row capacity. No partial send is implied.
queue-wait_budget = Waiting for the complete Report to fit the 1,000-row production window.

# Submission queue. Introduces the scheduled recheck of the submission context.
queue-next_check = Next context check:

# Submission queue. Persistent notice for an actionable queue issue.
queue-action_required = Submission queue needs attention

# Submission queue. Account change requires a choice. Never imply automatic reassignment.
queue-account_choice = Queued submissions belong to another account. Keep them for their released accounts or review and cancel them explicitly.

# Submission queue. Opens the queue to review work tied to other accounts.
queue-review_accounts = Review queued submissions

# Submission queue. Preserves pending work under its original account bindings.
queue-keep_accounts = Keep pending for their released accounts

# Submission queue. Introduces the scheduled retry or safety check time.
queue-next_retry = Next retry/check:

# Submission queue. The automatic retry limit was reached. User action is needed.
queue-retries_exhausted = Automatic retries are used up. Retry now explicitly or cancel for review.

# Submission queue. Final refusal of a whole submission.
queue-rejected = Rejected

# Submission queue. Introduces the service code for a permanent refusal.
queue-rejected_code = UEX permanently refused this Report:

# Submission queue. Recovery guidance after a permanent technical refusal.
queue-permanent_action = Update the app or report this technical code with the app version. Review the original data before preparing another Draft.

# Submission queue. The obsolete captured version prevents both retry and duplication.
queue-invalid_game_version = UEX no longer accepts the captured game version. Capture a new observation with a valid game version. This Report cannot be retried or duplicated with its captured version.

# Submission queue. User must reduce an oversized Report before another release.
queue-max_rows_exceeded = Reduce the Report to at most 500 rows, then review and release it again.

# Submission queue. The selected terminal must be resolved again from refreshed data.
queue-terminal_not_found = Refresh the vocabulary and select the terminal again in the returned Draft.

# Submission queue. The screenshot was invalid and must be prepared again before release.
queue-invalid_screenshot = Review and re-encode the private screenshot, then release the Draft again.

# Submission queue. Warns that a partial result is possible before showing the error.
queue-partial_error = Rows may have been stored before this error:

# Submission queue. Introduces the position of the row that caused the error.
queue-failed_row = Failing row:

# Submission queue. A missing receipt check blocks resubmission. A reason follows.
queue-receipt_check_required = The read-only receipt check is unavailable. This Report stays held and cannot be resubmitted:

# Submission queue. Introduces the technical code for which the receipt check finished.
queue-checked_code = Read-only receipt check completed for:

# Submission queue. A rate limit was applied before processing. The queue will wait for capacity.
queue-rate_limited = UEX refused this request before processing. Waiting with bounded backoff for the row/rate budget.

# Submission queue. The image failed before any row was processed, so bounded automatic retries are possible.
queue-image_unavailable = UEX could not handle the screenshot before processing any row. Retrying with bounded backoff.

# Submission queue. The daily limit applies to the exact token used in this attempt.
queue-daily_quota = The daily quota for the attempted app token is exhausted.

# Submission queue. A version upgrade is necessary before sending again.
queue-update_required = UEX does not accept this Tallyline version. Update the app before sending again.

# Submission queue. The first row is under cooldown. The complete Report stays together.
queue-duplicate_cooldown = The first row is already in cooldown. The complete Report waits before checking again.

# Submission queue. A duplicate suggests possible receipt without proving it. The earlier job follows.
queue-possibly_received = A duplicate is evidence that an earlier uncertain submission may have arrived. Review before release; earlier submission:

# Submission queue. The daily hold applies to all requests using this particular token.
queue-global_daily_quota = Requests using this app token are held: its daily quota is exhausted.

# Submission queue. All jobs wait for account recovery at the originating submission.
queue-global_account_pause = All submissions are paused: complete the account recovery action and use Retry now on the originating submission.

# Submission queue. A queue-wide API hold must be addressed on the original job.
queue-global_api_changed = All submissions are held: the UEX API changed. Use Retry now on the originating submission.

# Submission queue. Records a personal decision that the uncertain submission was received.
queue-mark_received = Mark received

# Submission queue. Records a personal decision that the uncertain submission was not received.
queue-mark_not_received = Mark not received

# Submission queue. Requests a read-only check for receipt evidence.
queue-check_unknown = Check UEX evidence

# Submission queue. Creates a distinct Draft for renewed review. It does not replay the original.
queue-duplicate_unknown = Duplicate as new Draft

# Submission queue. A copy needs a verified private region when the original report has an attachment.
queue-copy_evidence = Copying is unavailable until Tallyline can verify the original report and its private image region.

# Submission queue. The submitted state follows the user’s decision. Original uncertainty is retained.
queue-unknown_received = Report submitted by your received decision. The original attempt remains unknown.

# Submission queue. A personal non-receipt decision cannot rewrite the original result.
queue-unknown_not_received = Marked not received by you. The original outcome remains unknown.

# Submission queue. Verified evidence covers every row of a previously uncertain request.
queue-unknown_verified_full = Report submitted: every row has verified receipt evidence.

# Submission queue. Evidence confirms only a subset of rows.
queue-unknown_partial = Report partially accepted; the remaining rows are unresolved.

# Submission queue. Identifies one row backed by verified receipt evidence.
queue-verified_row = Verified row

# Submission queue. Label for the service record rather than the local Draft.
queue-uex_report = UEX report

# Submission queue. Withdrawal requires verified identifiers and current editability.
queue-unknown_withdrawal_unavailable = Withdrawal is unavailable here; verified editable UEX identities are required.

# Submission queue. Introduces the new Draft created independently of the original request.
queue-unknown_new_draft = Separate new Draft:

# Submission queue. A later duplicate is only a clue. The related submission identifier follows.
queue-unknown_duplicate_evidence = Later duplicate evidence, not proof; submission:

# Submission queue. Opens the evidence and timestamps of the initial attempt.
queue-unknown_details = Inspect original attempt

# Submission queue. Label for the trading terminal on the original attempt.
queue-terminal = Terminal

# Submission queue. Label for the submitted trading status of a row.
queue-row_status = Status

# Submission queue. The observation instant used in the request, independent of the attempt start.
queue-attempt_date = Attempted observation time:

# Submission queue. Introduces the recorded start time of the request.
queue-attempt_started = Attempt started:

# Submission queue. Introduces the recorded completion time of the request.
queue-attempt_ended = Attempt ended:

# Submission queue. Introduces the timestamp of a user resolution.
queue-decision_recorded = Your decision recorded:

# Submission queue. Introduces the scheduled quota check. This time is not a promised send time.
queue-quota_reset_check = Quota reset check:

# Submission queue. The token hold persists without a reliable reset time.
queue-quota_reset_unavailable = Quota reset time unavailable; this token remains held.

# Submission queue. A quota reset alone never authorises a send.
queue-quota_full_gate = Sending still requires all current checks to pass.

# Submission queue. Quota recovery cannot restore an exhausted attempt budget.
queue-quota_attempts_exhausted = Automatic attempts are exhausted. Cancel this report to review and release it again.

# Submission queue. Identifies the local row whose service status is displayed.
queue-lifecycle-row = Lifecycle row

# Submission queue. The service has not yet started reviewing this row.
queue-lifecycle-pending = UEX: pending

# Submission queue. Review is in progress at UEX.
queue-lifecycle-under_review = UEX: under review

# Submission queue. UEX is holding this row for the live game version.
queue-lifecycle-queued = UEX: queued for live version

# Submission queue. UEX approved the row. This is not a final consolidation.
queue-lifecycle-approved = UEX: approved

# Submission queue. Final UEX outcome for a consolidated row.
queue-lifecycle-consolidated = UEX: consolidated · final

# Submission queue. Final UEX outcome for a declined row.
queue-lifecycle-declined = UEX: declined · final

# Submission queue. Final UEX outcome for an expired row.
queue-lifecycle-expired = UEX: expired · final

# Submission queue. The service explicitly marks this record as editable.
queue-lifecycle-editable = Editable at UEX

# Submission queue. The service explicitly marks this record as non-editable.
queue-lifecycle-not_editable = Not editable at UEX

# Submission queue. Introduces the last check time for the service record.
queue-lifecycle-checked = Checked at:

# Submission queue. Requests a new read of service statuses without modifying a Report.
queue-lifecycle-refresh = Refresh lifecycle

# Submission queue. $row identifies the row and $job identifies its production submission.
queue-withdraw-row = Withdraw row { $row } from submission { $job } at UEX

# Submission queue. $row identifies the row and $job identifies its production submission.
queue-withdrawing = Withdrawing row { $row } of submission { $job }…

# Submission queue. $row identifies the row and $job identifies its production submission.
queue-withdrawn = Row { $row } of submission { $job } withdrawn at UEX.

# Submission queue. $row identifies the row and $job identifies its production submission.
queue-withdrawal-unavailable = UEX is unavailable. Withdrawal failed for row { $row } of submission { $job }.

# Submission queue. $row identifies the row and $job identifies its production submission.
queue-withdrawal-app-token = UEX refused withdrawal of row { $row } from submission { $job } because of the app token.

# Submission queue. $row identifies the row and $job identifies its production submission.
queue-withdrawal-check-account = UEX requested an account check when it refused withdrawal of row { $row } from submission { $job }.

# Submission queue. $row identifies the row and $job identifies its production submission.
queue-withdrawal-update-required = UEX required a Tallyline update to withdraw row { $row } from submission { $job }.

# Submission queue. $row identifies the row and $job identifies its production submission.
queue-withdrawal-acceptance-closed = UEX has paused this report type. Withdrawal failed for row { $row } of submission { $job }.

# Submission queue. $row identifies the row and $job identifies its production submission.
queue-withdrawal-daily-quota = The daily UEX quota is exhausted. Withdrawal failed for row { $row } of submission { $job }.

# Submission queue. $row identifies the row and $job identifies its production submission.
queue-withdrawal-rate-limited = UEX limited requests. Withdrawal failed for row { $row } of submission { $job }.

# Submission queue. $row identifies the row and $job identifies its production submission.
queue-withdrawal-api-changed = The UEX endpoint changed. Withdrawal failed for row { $row } of submission { $job }.

# Submission queue. $row identifies the row and $job identifies its production submission.
queue-withdrawal-invalid-response = The UEX reply did not confirm withdrawal of row { $row } from submission { $job }. Check UEX before retrying.

# Submission queue. $row identifies the row and $job identifies its production submission.
queue-withdrawal-not-found = UEX could not find row { $row } of submission { $job }. Withdrawal is unconfirmed.

# Submission queue. $row identifies the row and $job identifies its production submission.
queue-withdrawal-consolidated = UEX consolidated row { $row } of submission { $job }. It can no longer be withdrawn.

# Submission queue. $row identifies the row and $job identifies its production submission.
queue-withdrawal-uncertain = The outcome of withdrawing row { $row } from submission { $job } is unknown. Check UEX before retrying.

# Submission queue. $row identifies the row and $job identifies its production submission.
queue-withdrawal-interrupted = Withdrawal of row { $row } from submission { $job } was interrupted. Check UEX before retrying.

# Submission queue. $row identifies the row and $job identifies its production submission.
queue-withdrawal-retry = Retry withdrawal of row { $row } from submission { $job } at UEX

# Submission queue. $row identifies the row and $job identifies its production submission.
queue-resume-token = Resume the queue after checking the app token for row { $row } of submission { $job }

# Submission queue. $row identifies the row and $job identifies its production submission.
queue-resume-api = Resume the queue after reviewing the UEX change for row { $row } of submission { $job }

# Submission queue. $row identifies the row and $job identifies its production submission.
queue-resume-account = Resume the queue after account verification for row { $row } of submission { $job }

# Submission queue. $row identifies the row and $job identifies its production submission.
queue-resume-update = Resume the queue after updating Tallyline for row { $row } of submission { $job }

# Submission queue. $row identifies the row and $job identifies its production submission.
queue-resume-checking = Checking the account for row { $row } of submission { $job }.

# Submission queue. $row identifies the row and $job identifies its production submission.
queue-resume-check-later = The account check for row { $row } of submission { $job } is unavailable. Tallyline will check again.

# Submission queue. $row identifies the row and $job identifies its production submission.
queue-resume-rejected = Validate the original account again for row { $row } of submission { $job }.

# Submission queue. $row identifies the row and $job identifies its production submission.
queue-resume-verified = Account verified for row { $row } of submission { $job }.

# Submission queue. $row identifies the row and $job identifies its production submission.
queue-select-row = Select row { $row } from submission { $job }

# Submission queue. $row identifies the row and $job identifies its production submission.
queue-copied-row = Copied row { $row } from submission { $job }

# Submission queue. Resuming releases the hold without a new removal request.
queue-withdrawal-paused = Submissions are paused. Resuming the queue will not repeat the withdrawal.

# Submission queue. $time is the observation time, $rows counts Report rows and $attempts counts attempts to send.
queue-overview = Observed: { $time } · { $rows ->
        [one] { $rows } row
       *[other] { $rows } rows
    } · { $attempts ->
        [one] { $attempts } attempt
       *[other] { $attempts } attempts
    }
