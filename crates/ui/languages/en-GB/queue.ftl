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

# Capture queue. Tone advice for a repeated finding in one source.
queue-tone_low = Recent captures look washed out.

# Capture queue. Tone advice for a repeated finding in one source.
queue-tone_clipped = Recent captures have lost detail in bright areas.

# Capture queue. Tone advice for a repeated finding in one source.
queue-tone_both = Recent captures have low contrast and lost detail in bright areas.

# Capture queue. Tone advice for a repeated finding in one source.
queue-tone_causes = Possible causes include HDR or high in-game brightness or gamma.

# Capture queue. Tone advice for a repeated finding in one source.
queue-tone_clipboard = Clipboard

# Capture queue. Tone advice for a repeated finding in one source.
queue-tone_drop = Dropped images

# Capture queue. $number identifies the source folder without disclosing its path.
queue-tone_folder = Screenshot folder { $number }

# Capture queue. Tone advice for a repeated finding in one source.
queue-tone_hide_clipboard = Hide these hints for the clipboard

# Capture queue. Tone advice for a repeated finding in one source.
queue-tone_hide_drop = Hide these hints for dropped images

# Capture queue. $number identifies the source folder without disclosing its path.
queue-tone_hide_folder = Hide these hints for folder { $number }
# Capture queue. $source is a public label, $finding is the repeated tone finding.
queue-tone_announcement = { $source } · { $finding }

# Capture queue. $number is a session-local image number.
queue-capture_title = Image { $number }

# Capture queue. $number is the current image, $total is the number of admitted images.
queue-capture_position = Image { $number } of { $total }

# Capture queue. Status or action for one admitted screenshot.
queue-capture_waiting = Waiting for the first successful game version refresh.

# Capture queue. Status or action for one admitted screenshot.
queue-capture_settings = Waiting for game channel settings.

# Capture queue. Status or action for one admitted screenshot.
queue-capture_unknown = The folder has no known game channel. Choose one for this image.

# Capture queue. Status or action for one admitted screenshot.
queue-capture_ask = Choose the game channel for this image.

# Capture queue. $folder and $observed are the configured and observed game channel names.
queue-capture_conflict = The folder indicates { $folder }. The game was running on { $observed }. Choose the channel for this image.

# Capture queue. $channel is the game channel, $environment its UEX target, $number the image number.
queue-capture_choose = Use { $channel } for image { $number } · { $environment }

# Capture queue. $channel is the game channel, $environment is the assigned UEX environment.
queue-capture_ready = Ready for recognition · { $channel } · { $environment }

# Capture queue. Explicit, one-off search for the two panels in the original file.
queue-capture_locate = Find terminal panels locally

# Capture queue and saved page. Run panel recognition again on the same image.
queue-capture_reimport = Re-import image

# Saved page. Visible reason for the disabled action.
queue-capture_owned = This report uses the image. You cannot re-import it while the report is active.

# Capture queue. A requested image is no longer available for a local search or crop.
queue-capture_not_ready = This image is no longer ready for recognition in the queue. Check whether a report already uses it.

# Capture queue. One local search is running.
queue-capture_locating = Looking for the shop and location field…

# Capture queue. A complete search found no terminal clues.
queue-capture_wrong_screen = No terminal found. The image may show another screen, or the terminal may be too small or too far away.

# Capture queue. Cargo or prices without recognised English labels.
queue-capture_layout = The layout labels were not recognised. Check whether the game uses English.

# Capture queue. A title was found without a usable pair of panels.
queue-capture_incomplete = The terminal headings did not identify both panels. Set the corners manually.

# Capture queue. Several layouts fit the same image.
queue-capture_ambiguous = Several layouts match. Set the corners manually.

# Capture queue. Both panel borders were measured.
queue-capture_measured = Both outlines were found. Check the corners before using them.

# Capture queue. Only the shop outline is projected.
queue-capture_estimate_shop = The shop outline is an estimate. Check both panels.

# Capture queue. Only the location outline is projected.
queue-capture_estimate_field = The location field is an estimate. Check both panels.

# Capture queue. Provisional layout proposals.
queue-capture_estimate_both = Both outlines are estimates. Check all corners.

# Capture queue. Open the corner controls for this image.
queue-capture_crop = Crop manually

# Capture queue. Open the unconfirmed suggestions in the editor.
queue-capture_review_corners = Review corners

# Capture queue. The source digest no longer matches.
queue-capture_original_changed = The original file has changed. Restore it to inspect this image.

# Capture queue. The original cannot be read at full size.
queue-capture_original_missing = Cannot read the original at full size. Check the file and try again.

# Capture queue. Technical failure without a screen classification.
queue-capture_reader = Local recognition is unavailable. You can still crop manually.

# Capture queue. Local worker busy or unavailable.
queue-capture_unavailable = Inspection is unavailable. Try again when the local worker is ready.

# Capture queue. Private review of the selected capture only.
queue-capture_privacy = Local inspection only. Enter the private header boundary and check both outlines. Nothing is attached, sent or saved.

# Capture queue. Voluntary reading of the masked shop area.
queue-shop_read = Read shop locally

# Capture queue. A local commodity catalogue is required for shop readings.
queue-shop_cache = Refresh the commodity list in Reference data before reading the shop.

# Capture queue. The local reader is working on the corrected shop area.
queue-shop_waiting = Reading the shop locally…

# Capture queue. Reading failed or the worker could not take the request.
queue-shop_unavailable = Local shop reading is unavailable. Check the image manually.

# Capture queue. The reader found no complete card it could use.
queue-shop_empty = No complete cards could be read reliably. Check the shop corners and try again.

# Capture queue. Returns keyboard focus from an image detail to its field.
queue-shop_back = Back to field

# Capture queue. No suggestion is applied to a report.
queue-shop_review = Check each suggestion against the image. Your report is unchanged.

# Capture queue. $name is a commodity. $price, $quantity and $sizes are localised values or uncertainty labels.
queue-shop_row = { $name } · Price (aUEC/SCU) { $price } · Quantity (SCU) { $quantity } · Cargo sizes (SCU) { $sizes }

# Capture queue. A card lacks a reliable commodity match.
queue-shop_unknown = Uncertain commodity

# Capture queue. A mandatory local decision about a card with competing identities.
queue-shop_pick = Choose a commodity for this preview or exclude this row.

# Capture queue. Navigate competing matches for the same card.
queue-shop_previous = Previous commodity choices

# Capture queue. Show more matches without choosing one.
queue-shop_next = Next commodity choices

# Capture queue. $name is the catalogue entry, $id its untranslated UEX identifier.
queue-shop_candidate = { $name } · UEX ID { $id }

# Capture queue. Leave the card visible and omit it from the comparison.
queue-shop_exclude = Exclude from comparison

# Capture queue. Row label after the user excludes this card.
queue-shop_excluded = Excluded from comparison

# Capture queue. Return an excluded or assigned card to the undecided state.
queue-shop_reopen = Clear choice

# Capture queue. A single price or quantity cannot be read reliably.
queue-shop_uncertain = Uncertain

# Capture queue. Accessible name of the masked shop image with a field outline.
queue-shop_overview = Shop with highlighted field

# Capture queue. Accessible name of the separate magnified field image.
queue-shop_detail = Field detail

# Capture queue. Action to magnify the field by another whole step.
queue-shop_zoom_in = Enlarge detail

# Capture queue. Action to reduce field magnification by one whole step.
queue-shop_zoom_out = Reduce detail

# Capture queue. Advice when no reliable digit height is available.
queue-shop_unmeasured = Text height is unclear. Adjust the zoom to check the field.

# Capture queue. Field button. $value is a catalogue name or a localised uncertainty label.
queue-shop_commodity = Commodity · { $value }

# Capture queue. Field button. $value is the localised unit price or an uncertainty label.
queue-shop_price = Price (aUEC/SCU) · { $value }

# Capture queue. Field button. $value is the localised quantity or an uncertainty label.
queue-shop_quantity = Quantity (SCU) · { $value }
# Capture queue. Field button. $value lists the container sizes in SCU or marks the reading as uncertain.
queue-shop_sizes = Cargo sizes (SCU) · { $value }

# Capture queue. Explains why the field has no detail view.
queue-shop_missing = No image region is available for this field. Check the shop image below.

# Capture queue. The shop below belongs only to the current source.
queue-shop_kept_missing = This field has no image region in the kept shop.

# Capture queue. Action to inspect one of several possible areas. $position is the one-based index and $count is the total.
queue-shop_region = View area { $position } of { $count }

# Capture queue. Local terminal check in progress.
queue-terminal_waiting = Comparing cached assortments…

# Capture queue. Work budget exceeded.
queue-terminal_limit = Too many entries to compare. Check the location and read the shop again.

# Capture queue. A local comparison could not be completed.
queue-terminal_unavailable = Terminal check unavailable. Check the location or read the shop again.

# Capture queue. Explicit, session-only choice among uncertain matches.
queue-terminal_pick = Choose the terminal shown in this image. Use the UEX ID to distinguish identical names.

# Capture queue. Show the previous page of candidates.
queue-terminal_previous = Previous terminals

# Capture queue. Show the next page of candidates.
queue-terminal_next = Next terminals

# Capture queue. Current terminal name and ID follow this label.
queue-terminal_chosen = Selected terminal

# Capture queue. Discard the comparison choice on this image.
queue-terminal_clear = Clear terminal choice

# Capture queue. The cached assortment contains the recognised goods.
queue-terminal_match = All clearly recognised goods are listed on this side.

# Capture queue. The assortment evidence is insufficient.
queue-terminal_no_reference = Too little current data to compare this assortment.

# Capture queue. The names of missing goods follow.
queue-terminal_mismatch = Check the terminal. These goods are missing from the cached list for this side.

# Capture queue. Action for one corrected shop in memory.
queue-shop_pin = Keep shop for comparison

# Capture queue. Drops the retained display and restores single-image review.
queue-shop_clear = Clear comparison

# Capture queue. Only one masked shop can be held at a time.
queue-shop_review_options = Review this image alone or keep its masked shop in memory to compare a second image. Refreshing reference data clears the comparison.

# Capture queue. The retained capture, with $image the numbered label, $terminal the location, $side the suggested side and $time the recording time.
queue-shop_kept = Kept for comparison · { $image } · { $terminal } · { $side } · { $time }

# Capture queue. Why the current readings cannot be compared.
queue-shop_separate = Compare two images from the same terminal, side, channel and UEX environment. Both need reliable capture times at most ten minutes apart.

# Capture queue. The local readings do not identify a source.
queue-shop_review_needs = To preview readings, check the capture time, select a terminal and make sure the trade side is clear.

# Capture queue. Two readings for the same field disagree.
queue-shop_difference = The readings differ. Neither value is confirmed.

# Capture queue. Switch displayed evidence. $image is the numbered source and $field the field label with its reading.
queue-shop_source = { $image } · { $field }

# Capture queue. Missing or ambiguous commodity match in the two shops.
queue-shop_no_match = No unique match for this commodity in both images.

# Capture queue. Additional preview rows do not establish which goods are missing.
queue-shop_other_rows = Kept rows without a unique match. Both previews may be incomplete.

# Capture queue. $image identifies the kept image, $row its original preview position and $field the localised reading.
queue-shop_unpaired = { $image } · Row { $row } · { $field }

# Capture queue. No heading applies to the leading cards of the current shop.
queue-shop_leading = The first cards have no visible heading. Compare an adjoining image to check their section.

# Capture queue. A neutral heading alone cannot establish Buy or Sell.
queue-shop_side_unclear = The trade side is unclear. Capture the shop with an open In Stock or In Demand heading.

# Capture queue. An unmeasured scrollbar prevents leading cards from inheriting a heading.
queue-shop_missing_track = The first cards are hidden. Include the section heading and scrollbar in your capture.

# Capture queue. $number identifies the queue image that inherits the heading.
queue-shop_continued = The open section continues in image { $number }. Check the first cards against the earlier heading.

# Capture queue. $number identifies the uppermost image in scroll order.
queue-shop_before = Part of the list is missing above image { $number }.

# Capture queue. $number identifies the lowest image in scroll order.
queue-shop_after = Part of the list is missing below image { $number }.

# Capture queue. $first and $second identify queue images in scroll order.
queue-shop_between = There is a gap between images { $first } and { $second }.

# Capture queue. Store the comparison on this device.
queue-save_draft = Save local draft

# Capture queue. Local storage is still processing the request.
queue-save_waiting = Saving draft on this device…

# Capture queue. The complete worksheet was saved.
queue-save_done = Draft saved locally.

# Capture queue. An explicit grouping decision is required.
queue-save_nearby = These open drafts cover the same terminal and time window. A separate draft keeps their readings unchanged.

# Capture queue. $report is the numeric ID of an open local report.
queue-save_report = Open draft · Report { $report }

# Capture queue. $report is the matching draft number for this comparison.
queue-join_compare = Compare with draft { $report }

# Capture queue. $value includes a field label and unit or a missing value notice.
queue-join_value = Queue · { $value }

# Capture queue. Use the displayed incoming field, including an explicit empty selection.
queue-join_use = Use queue value

# Capture queue. A new commodity has no competing saved row.
queue-join_unique = Only the queue contains this commodity. Its values stay selected.

# Capture queue. Selected source of the displayed difference.
queue-join_selected = Queue value selected

# Capture queue. $report is the chosen destination number in the confirmation.
queue-join_summary = All reviewed images will move from the queue to draft { $report }. Other drafts will stay unchanged.

# Capture queue. $report identifies the draft receiving the reviewed pages and field decisions.
queue-join_save = Add images to draft { $report }

# Capture queue. $report identifies the updated draft after a successful transfer.
queue-join_done = Images added to draft { $report }. Review it on Home.

# Capture queue. Checking a selected report without saving it.
queue-join_waiting = Comparing the images with the draft locally…

# Capture queue. A report or incoming source is ineligible.
queue-join_invalid = Cannot add these images. Check the 24-hour limit, page count and saved images.

# Capture queue. Keep the existing reports unchanged.
queue-save_separate = Create a separate draft

# Capture queue. The previous grouping decision is no longer valid.
queue-save_changed = The selection or a matching draft changed. Check the images and save again.

# Capture queue. A complete set of working values and sources is required.
queue-save_invalid = Check the images and field values before saving a local draft.

# Capture queue. Recheck the reserve before another save attempt.
queue-save_space = Check the free space in the queue, then save again.

# Capture queue. Storage could not confirm the result.
queue-save_unavailable = Saving could not be confirmed. Check your local drafts before trying again.

# Capture queue. Some numeric edits have not been applied.
queue-save_pending = Apply or correct all edited values before saving.

# Capture queue. Combine the two checked shop images for a read-only review.
queue-group_preview = Preview combined readings

# Capture queue. Close the combined review without clearing the kept image.
queue-group_hide = Hide combined readings

# Capture queue. Polite status while the local worker groups the two readings.
queue-group_waiting = Comparing both images locally…

# Capture queue. A name choice or exclusion applies only to the corrected image.
queue-group_unavailable = Cannot combine these images. Resolve or exclude unclear names in both images and check the shop readings again.

# Capture queue. Review one shop without pinning a comparison or writing a draft.
queue-single_preview = Preview this image’s readings

# Capture queue. Preserve the choices on the same image.
queue-single_hide = Hide this image’s readings

# Capture queue. Local assessment of one image is running.
queue-single_waiting = Checking this image’s readings locally…

# Capture queue. No usable review for the selected image.
queue-single_unavailable = Cannot prepare this image for review. Resolve or exclude unclear names and check the shop readings again.

# Capture queue. $first is the page in scroll order. $second is the original image number in the queue.
queue-group_image = Page { $first } · Image { $second }

# Capture queue. Only the scroll intervals have been checked.
queue-shop_covered = The scrollbar shows no gap. Check the headings and cards in both images.

# Capture queue. Source of the assigned game channel. Never display the path.
queue-capture_source_path = Channel detected from the folder path

# Capture queue. The folder has a fixed game channel.
queue-capture_source_fixed = Channel set for the folder

# Capture queue. The user chose the game channel for this image.
queue-capture_source_user = Channel chosen for this image

# Capture queue. Status or action for one admitted screenshot.
queue-capture_previous = Previous image

# Capture queue. Status or action for one admitted screenshot.
queue-capture_next = Next image

# Capture queue. $count selects the plural form and $number is the localised count.
queue-capture_pending =
    { $count ->
        [one] { $number } image awaiting channel confirmation
       *[other] { $number } images awaiting channel confirmation
    }

# Capture queue. Move to another unresolved image, wrapping at the end of the queue.
queue-capture_next_pending = Next image awaiting a channel

# Capture queue. Status or action for one admitted screenshot.
queue-capture_rejected = The game version history could not be updated. Check the system clock and refresh reference data.

# Capture queue. Status or action for one admitted screenshot.
queue-capture_changed = The image has changed. Check its current status.

# Capture queue. The original queue entry could not be matched before the write.
queue-capture_rejected_choice = This choice no longer matches the queue. Nothing was saved. Restart Tallyline to reload the image.

# Capture queue. $number identifies the image whose choice is awaiting local confirmation.
queue-capture_choice_saving = Saving the game channel for image { $number }.

# Capture queue. The worker did not receive the choice for image $number.
queue-capture_choice_undelivered = Could not send the choice for image { $number }. Choose a channel again.

# Capture queue. The local write for image $number may have succeeded. Do not retry it.
queue-capture_choice_uncertain = Could not confirm the saved channel for image { $number }. Restart Tallyline to check it.

# Capture queue. The worker has stopped or the session has run out of request numbers.
queue-capture_choice_exhausted = Restart Tallyline before choosing another game channel.

# Capture queue. $time is the selected UTC capture time, including fractional seconds.
queue-time_expired = { $time } is too old for release. Keeping this time permanently blocks release of any draft containing this image.

# Capture queue. Return to the suggested or entered capture time without saving.
queue-time_review = Review the capture time

# Capture queue. Accept this expired capture time after the warning.
queue-time_keep = Keep this time for local review only

# Capture queue. $number identifies the image whose timestamp is being saved.
queue-time_saving = Saving the capture time for image { $number }.

# Capture queue. No timestamp was written for image $number.
queue-time_undelivered = Could not send the time for image { $number }. Confirm the capture time again.

# Capture queue. The timestamp for image $number may have been stored.
queue-time_uncertain = Could not confirm the saved time for image { $number }. Restart Tallyline to check it.

# Capture queue. The local worker has stopped or exhausted its request numbers.
queue-time_exhausted = Restart Tallyline before confirming another capture time.

# Capture queue. Source of the displayed UTC time.
queue-capture_file_name = Time from the file name

# Capture queue. The file may be a copy.
queue-capture_modified = Time from file modification

# Capture queue. Detected during automatic monitoring.
queue-capture_clipboard = Time of the clipboard change

# Capture queue. An image arrived without a file.
queue-capture_paste = Time of pasting or dropping the image

# Capture queue. The user supplied or confirmed this time.
queue-capture_user_time = Time confirmed by you

# Capture queue. An uncertain time needs confirmation on the report.
queue-capture_check_time = Check the capture time before releasing the report.

# Capture queue. Keep the exact suggested time for this image.
queue-capture_confirm_time = Confirm the suggested capture time

# Capture queue. A replacement for the uncertain timestamp of this image.
queue-capture_time_input = Earlier capture time (UTC)

# Capture queue. The editor accepts a whole UTC second before the suggestion.
queue-capture_time_format = Use YYYY-MM-DD HH:MM:SS. Enter a time earlier than the suggestion.

# Capture queue. Announced for an invalid date, the suggestion itself or a later time.
queue-capture_time_invalid = Enter a valid UTC time before the suggested capture time, e.g. 2026-01-31 14:30:00.

# Capture queue. $version is the observed game version at capture time.
queue-capture_certain = Game version confirmed · { $version }

# Capture queue. $version is the last game version observed before the image.
queue-capture_provisional = Provisional game version · { $version }

# Capture queue. $version is the only candidate for an uncertain game version.
queue-capture_uncertain = Check the game version · { $version }

# Capture queue. $version and $alternative are the observations on either side of the image.
queue-capture_patch = Check which game version was active · { $version } or { $alternative }

# Capture queue. UEX has no version for this environment.
queue-capture_no_version = Game version unknown. Release blocked.

# Capture queue. Announce $outcome and the counts together. $imported, $skipped and
# $older count confirmed results. $affected counts entries with problems, including links.
queue-capture_scan_summary = { $outcome } Imported { $imported } · Skipped { $skipped } · Outside the time filter { $older } · Affected entries { $affected }

# Capture queue. $reason explains the problem and $count counts the affected entries.
queue-capture_count = { $reason } · { $count }

# Capture queue. Accessible group for previously recorded failures.
queue-capture_startup = At last startup

# Capture queue. Accessible group for the most recent scan.
queue-capture_last_scan = Last folder scan

# Capture queue. Count at startup, separate from the most recent scan.
queue-capture_at_start = Files already set aside at last startup

# Capture queue. A decode was interrupted and will not restart automatically.
queue-capture_interrupted = Image decoding interrupted. No automatic retry.

# Capture queue. Outcome of the last folder scan.
queue-capture_scan_complete = Import finished.

# Capture queue. The scan finished but some entries could not be imported.
queue-capture_scan_with_issues = Import finished with problems.

# Capture queue. Outcome of the last folder scan.
queue-capture_scan_disabled = Import skipped. This folder is disabled.

# Capture queue. Outcome of the last folder scan.
queue-capture_scan_cancelled = Import cancelled. Images already imported are kept.

# Capture queue. Outcome of the last folder scan.
queue-capture_scan_root_failure = Import stopped. Check the folder location and permissions.

# Capture queue. Further imports are blocked until the saved results are verified.
queue-capture_scan_register_error = Import blocked. Tallyline could not confirm which images were saved. Check the image list.

# Capture queue. Reason shown beside the number of affected files.
queue-capture_scan_unreadable = Cannot read the file or folder. Check access permissions.

# Capture queue. Reason shown beside the number of affected files.
queue-capture_scan_changed = File or folder changed

# Capture queue. Reason shown beside the number of affected files.
queue-capture_scan_link = Skipped a link

# Capture queue. Reason shown beside the number of affected files.
queue-capture_scan_time = Invalid capture time

# Capture queue. Reason shown beside the number of affected files.
queue-capture_scan_clock = Timing interrupted

# Capture queue. Reason shown beside the number of affected files.
queue-capture_scan_timeout = Time limit exceeded

# Capture queue. Reason shown beside the number of affected files.
queue-capture_scan_unstable = File still changing

# Capture queue. Reason shown beside the number of affected files.
queue-capture_scan_declined = Import declined

# Capture queue. Reason shown beside the number of affected files.
queue-capture_scan_file_size = File too large

# Capture queue. Reason shown beside the number of affected files.
queue-capture_scan_header = Image header too large

# Capture queue. Reason shown beside the number of affected files.
queue-capture_scan_pixels = Too many pixels

# Capture queue. Reason shown beside the number of affected files.
queue-capture_scan_profile = Colour profile too large

# Capture queue. Reason shown beside the number of affected files.
queue-capture_scan_memory = Not enough memory to decode safely

# Capture queue. Reason shown beside the number of affected files.
queue-capture_scan_hdr = Unsupported HDR format. Use an SDR copy.

# Capture queue. Reason shown beside the number of affected files.
queue-capture_scan_colour = HDR or unsupported colour encoding. Use an SDR copy.

# Capture queue. Reason shown beside the number of affected files.
queue-capture_scan_format = Unsupported format. Use PNG, JPEG or BMP.

# Capture queue. Reason shown beside the number of affected files.
queue-capture_scan_decode = Cannot read the image. Check whether it opens in an image viewer.

# Capture queue. Read one entry in the local file register.
queue-retry_review = Review files set aside

# Capture queue. The read is in progress.
queue-retry_reading = Checking the local register…

# Capture queue. Continue after the current entry.
queue-retry_next = Next file set aside

# Capture queue. No eligible entry follows the current position.
queue-retry_end = No further files to re-import.

# Capture queue. The lookup could not be completed.
queue-retry_unavailable = Could not read the register. Try again.

# Capture queue. Read-only field shown only on request.
queue-retry_original = Original file path

# Capture queue. Reveal local file information.
queue-retry_show = Show original path

# Capture queue. Conceal local file information.
queue-retry_hide = Hide original path

# Capture queue. The original registration instant, $time in UTC.
queue-retry_observed = Registered { $time }

# Capture queue. No enabled session folder includes this file.
queue-retry_folder = Enable the original folder in Settings and check its file types and subfolders.

# Capture queue. Warn that the retry uses current folder settings.
queue-retry_hint = Check the original path before retrying. The folder’s time filter still applies.

# Capture queue. Retry one reviewed file through folder $number.
queue-retry_action = Re-import file from folder { $number }

# Capture queue. A single retry from folder $number is running.
queue-retry_running = Re-importing one file from folder { $number }…

# Capture queue. Cancel only this retry from folder $number.
queue-retry_cancel = Cancel re-import from folder { $number }

# Capture queue. Discard this local review without retrying.
queue-retry_close = Close file review
