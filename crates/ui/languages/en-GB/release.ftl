# Report release. Heading for the final review before a Report enters the queue.
release-title = Release Report

# Report release. Explains that release repeats all checks and uses the same queue for a dry run.
release-full_gate = Release checks every entered row, current decisions, observation time, account and private evidence again. Test uses the same queue in dry-run mode.

# Report release. Commits the Report to the queue in the mode shown to the user.
release-manual = Release Report in shown mode

# Report release. Queues a test request to UEX. Use the same wording in the setup instructions.
release-test = Send test through queue

# Report release. Accepts the existing observation age without moving the timestamp.
release-confirm_age = Confirm unchanged observation age

# Report release. A stale release request must be reviewed again.
release-changed = The displayed account, Report or settings changed. Review the current state before trying again.

# Report release. $row identifies the local row, $commodity is its UEX ID and $reason is the translated warning.
release-blocked_row = Row { $row } · Commodity { $commodity } – { $reason }

# Report release. No row contains an entered value.
release-no_entered_rows = Enter values for at least one commodity before releasing the Report.

# Report release. The entered price still requires approval.
release-confirm_price = Confirm the price in review.

# Report release. The entered stock still requires approval.
release-confirm_stock = Confirm the stock in review.

# Report release. The selected status still requires approval.
release-confirm_status = Confirm the status in review.

# Report release. The row has no price.
release-missing_price = Enter the price per SCU.

# Report release. The row has no stock quantity. A known zero counts as entered.
release-missing_stock = Enter the stock in SCU.

# Report release. The row has no status.
release-missing_status = Select a status.

# Report release. The row limit never authorises silent omission.
release-rows = A Report can contain at most 500 entered rows. Split and review it explicitly; no rows are omitted automatically.

# Report release. A referenced value is unavailable or unknown in the current data.
release-reference = Current matching references are unavailable or a selected value is unknown. Refresh and review the Report.

# Report release. A known zero is valid. An unknown stock quantity must not become zero.
release-stock = Stock must be a supported whole SCU quantity, including a known zero.

# Report release. Requires a fresh read-only account validation in this session.
release-account = Validate this account read-only in this session before sending.

# Report release. The requirement cannot be read, so sending is blocked.
release-policy = The current account screenshot policy is unavailable. Sending remains closed.

# Report release. Requires confirmation of the exact evidence attached to this Report.
release-preview = Confirm the exact private screenshot preview before release.

# Report release. Requests the original observation time, independent of file processing time.
release-time = Review and confirm the original screenshot observation time.

# Report release. The attachment working copy failed verification.
release-working_copy = The selected private screenshot could not be verified. Review its attachment.

# Report release. The observation must match a supported version of the selected environment.
release-version = A known game version is required for the observation and selected environment.

# Report release. A current version cannot establish which game build produced an older capture.
release-version_history = Historical game-version evidence is unavailable for this older capture. Release remains closed; a current version string does not prove the capture version.

# Report release. Asks the user to verify both the game channel and the destination.
release-environment = Confirm the observed game environment and its target mapping.

# Report release. The durable history could not be checked before release.
release-history = Committed observation history is unavailable. Release remains closed.

# Report release. A newer accepted observation requires a separate decision for this exact row.
release-newer = A newer observation was already accepted. Review that exact row and its observation before explicitly confirming an older submission.

# Report release. An uncertain newer outcome must be resolved first.
release-unknown_newer = A newer request may have been processed. Resolve its uncertain outcome before releasing this older observation.

# Report release. A service pause must not change the account or values bound to a release.
release-acceptance = UEX currently refuses submissions for this target. The released values and account remain fixed.

# Report release. Returns to the unfinished setup from the test workflow.
release-back_setup = Back to setup

# Report release. Explains the effect of a test submission. Quote the test action exactly.
release-onboarding_test = Prepare a manual report, then choose Send test through queue. UEX checks your data and any required screenshot without storing a report or changing price references.

# Report release. Starts preparing a test without sending it.
release-prepare_test = Prepare a test Report

# Report release. Column heading identifying the commodity under review.
release-commodity = Commodity

# Report release. Column heading for the entered trade price.
release-price = Price

# Report release. Column heading for the reported quantity in SCU.
release-stock_value = Stock

# Report release. Column heading for the reported trading status.
release-status = Status

# Report release. Introduces the most recent accepted observation for this row.
release-newest_observation = Newest accepted observation:

# Report release. Introduces the account associated with that accepted observation.
release-account_value = Account:

# Report release. First part of an explicit override action, before the row identifier.
release-older_prefix = Send older row

# Report release. Completes the older-row override action after the row identifier.
release-older_suffix = anyway

# Report release. New proof of receipt blocks release of a duplicate. Direct the user to the original history.
release-resolved_duplicate_origin = The original submission now has verified received rows. This duplicate cannot be released; inspect the original history.
