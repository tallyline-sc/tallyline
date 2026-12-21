# Value review. Heading for both effective stock tolerance limits.
review-stock_tolerance = Effective tolerance

# Value review. Joins the relative and absolute SCU limits. Both must be exceeded.
review-and = and

# Value review. In-game cargo unit abbreviation. Keep uppercase.
review-scu = SCU

# Value review. Stock heading followed by a commodity identifier.
review-stock = Stock · commodity

# Value review. Opens confirmation for the stock of the named commodity.
review-confirm_stock = Confirm stock for commodity

# Value review. Both baseline tolerances may be tightened separately. Keep the two units.
review-policy_scu = Provisional public-corpus baseline: 20 % and 16 SCU; independently tighten-only.

# Value review. Heading for the three kinds of manual value checks.
review-title = Price, stock and status review

# Value review. Waiting for the current snapshot before computing decisions.
review-pending = Review is waiting for the latest saved values and references.

# Value review. Follows the count of major deviations in the summary.
review-major_count = major

# Value review. Follows the count of minor deviations in the summary.
review-minor_count = within tolerance

# Value review. Follows the number of decisions still blocking release.
review-required_count = confirmations required

# Value review. Follows the count of unchecked fields, which can include non-blocking cases.
review-unreviewed_count = unreviewed

# Value review. Approval applies only to the value and leaves the Report in Draft.
review-scope = Check the differences against your source. Confirming a value keeps the Report in Draft.

# Value review. Moves to the preceding required decision without approving it.
review-previous = Previous decision (Shift+F8)

# Value review. Moves to the next required decision without approving it.
review-next = Next decision (F8)

# Value review. Price heading followed by the commodity identifier.
review-price = Price · commodity

# Value review. Status heading followed by the commodity identifier.
review-status = Status · commodity

# Value review. Caption for how old the reference was during the check.
review-age = age at review

# Value review. The compared value is from this user's accepted LIVE report.
review-accepted_source = Your accepted report

# Value review. Identifies the commodity-wide average used when no terminal price exists.
review-average = Commodity average

# Value review. The selected terminal has no previous value for this comparison.
review-no_terminal = No terminal reference

# Value review. The prior is older than its effective freshness limit.
review-outdated = Reference outdated

# Value review. Percentage change cannot be computed, for example when the prior is zero.
review-percentage_unavailable = Percentage unavailable

# Value review. An exact result cannot be represented. Avoid suggesting equality.
review-precision_unavailable = Exact comparison unavailable

# Value review. Label for the signed change from the reference.
review-difference = Difference

# Value review. Unit suffix for a price per unit of cargo.
review-per_scu = per SCU

# Value review. Introduces the active relative price threshold.
review-tolerance = Effective price tolerance

# Value review. Marks a major difference requiring a decision for a submitted field.
review-major = Major deviation

# Value review. Marks a smaller difference and asks the user to cross-check it.
review-minor = Within tolerance · please cross-check

# Value review. A prior decision no longer applies to the current assessment.
review-revoked = Approval revoked · confirm the current value

# Value review. Approval belongs to this exact value only.
review-confirmed = Confirmed for this value

# Saved OCR draft. $commodity is the numeric UEX identifier of the affected commodity.
review-save_failed = Could not save the price confirmation for commodity { $commodity }. Check the latest comparison.

# Saved OCR draft. $commodity identifies the commodity whose stock confirmation failed.
review-stock_save_failed = Could not save the stock confirmation for commodity { $commodity }. Check the latest comparison.

# Saved OCR draft. The worker is committing one explicit price decision.
review-saving_price = Saving price confirmation…

# Saved OCR draft. The local worker is saving the confirmed quantity in SCU.
review-saving_stock = Saving stock confirmation…

# Value review. Opens confirmation for the price of the named commodity.
review-confirm_price = Confirm price for commodity

# Value review. Opens confirmation for the status of the named commodity.
review-confirm_status = Confirm status for commodity

# Value review. Dialog title asking the user to inspect the displayed value.
review-confirm_title = Confirm this exact value

# Value review. Introduces the numeric status code in the dialog.
review-status_value = Status code:

# Value review. Confirms the displayed field only. This action never submits the Report.
review-approve = Approve this exact value

# Value review. Closes the value confirmation without granting approval.
review-cancel = Cancel

# Value review. A field has not yet been reviewed. This alone does not block release.
review-unreviewed = Unreviewed

# Value review. A decision must be made before the Report can be released.
review-required = Confirmation required

# Review update. $commodity is the numeric commodity ID. F8 navigates to a decision.
review-new_price = The price for commodity { $commodity } needs confirmation. Press F8 to review.

# Review update. $commodity is the numeric commodity ID. Stock is a quantity in SCU.
review-new_stock = The stock for commodity { $commodity } needs confirmation. Press F8 to review.

# Review update. $commodity is the numeric commodity ID. Status is the inventory level.
review-new_status = The status for commodity { $commodity } needs confirmation. Press F8 to review.

# Value review. Fallback when a value or its comparison is unavailable.
review-unavailable = Unavailable

# Value review. No retained image preview is available for this Draft.
review-no_preview = No private screenshot preview is available for this Draft.

# Value review. Directs the user to the saved screenshot to verify a reading.
review-view_attachment = View the saved private screenshot in the attachment section to cross-check the source.

# Value review. Retries the review using the most recently saved values.
review-retry = Review latest saved values

# Value review. Approval is paused while the reference comparison is refreshed.
review-updating = Updating reference checks. Approval is unavailable until the check finishes.

# Value review. Introduces the summary of all four review counters.
review-summary_prefix = Review:

# Value review. Explains what the decision covers and how editing invalidates it.
review-approval_scope = This approves the displayed value at its current deviation level. Editing the value clears this approval.

# Value review. Identifies cached service parameters as the source of the price rule.
review-policy_uex = Price policy: cached UEX parameters

# Value review. Identifies the verified fallback used when cached parameters cannot apply.
review-policy_fallback = Price policy: documented fallback, verified

# Value review. Only the commodity-wide comparison uses the doubled threshold.
review-average_band = Twice this tolerance applies to a commodity average.

# Review and reference age. $unit selects day, hour, minute or second. $count is the whole number of those units.
review-elapsed =
    { $unit ->
        [day] { $count ->
            [one] { $count } day
           *[other] { $count } days
        }
        [hour] { $count ->
            [one] { $count } hour
           *[other] { $count } hours
        }
        [minute] { $count ->
            [one] { $count } minute
           *[other] { $count } minutes
        }
       *[second] { $count ->
            [one] { $count } second
           *[other] { $count } seconds
        }
    }

# Screenshot review. Heading for the group of pages from a terminal.
review-group_title = Screenshot review

# Screenshot review. Review only. No absence decision or edits are applied.
review-group_scope = These hints leave the draft unchanged. Check the original screenshots before editing.

# Screenshot review. The track and all required sections are covered.
review-group_full = The scroll track has no gaps and the required sections are expanded.

# Screenshot review. The track is covered but a section is closed or unclear.
review-group_sections = Section coverage is unclear. Check expanded headings and the overlap between pages.

# Screenshot review. At least one scrollbar could not be measured.
review-group_unknown = The scroll position is unclear. Include the scrollbar on every page.

# Screenshot review. $number is the first page in reading order.
review-group_before = Gap before page { $number }

# Screenshot review. $number identifies the page reaching furthest down the track.
review-group_after = Gap after page { $number }

# Screenshot review. $first and $second identify the pages around a scroll gap.
review-group_between = Gap between pages { $first } and { $second }

# Screenshot review. The name line was cut off at a viewport edge.
review-group_clipped = A name is cut off. Capture the whole card to check it.

# Screenshot review. A name has no bounded set of candidates.
review-group_unbounded = A name is unclear. Tallyline cannot tell which goods are absent.

# Screenshot review. No reliable catalogue is available.
review-group_unavailable = There is no current comparison for this terminal.

# Screenshot review. A valid reference has no price rows on this side.
review-group_empty = UEX lists no goods on this side of the terminal.

# Screenshot review. $name is a commodity seen only on a partial card.
review-group_partial = Only partly visible · { $name }

# Screenshot review. $name is listed but neither observed nor already in the draft.
review-group_unobserved = Not observed · { $name }

# Screenshot review. $name has a valid price only on the opposite trade side.
review-group_opposite = Listed on the opposite side · { $name }

# Screenshot review. $name is absent from both sides of the catalogue.
review-group_unexpected = Not listed at this terminal · { $name }

# Screenshot review. $name has an unreliable price on the other side.
review-group_unverified = Check the trade side · { $name }

# Screenshot review. $name is in the draft but cannot be found in the scans.
review-group_entered = Not observed, already in the draft · { $name }

# Screenshot review. Track gaps and unresolved observations can leave a report incomplete.
review-group_incomplete = Capture may be incomplete

# Screenshot review. More than one card for $name is visible on the same page.
review-group_repeated = Multiple cards on one page · { $name }

# Screenshot review. An uncertain name has a bounded set of candidates.
review-group_ambiguous = Check the spelling of an uncertain commodity name.

# Applied prices and stock in the queue. $major counts fields beyond tolerance and $minor counts differences within it.
review-working_deviations = Working values · Major deviations { $major } · Minor deviations { $minor }

# Go backwards through deviations in the queue without confirming a value.
review-previous_deviation = Previous deviation (Shift+F8)

# Go forwards through deviations in the queue without confirming a value.
review-next_deviation = Next deviation (F8)

# A local preview of one image or a comparison. No submission takes place.
review-worksheet_help = Choose price and stock separately. Changing images, terminal or commodity choices discards unsaved edits. Saving keeps your readings and masked image regions on this device. Nothing is sent to UEX.

# Literal prices disagree. No automatic choice is possible.
review-choice_price = Prices differ. Compare the original cards before choosing.

# Literal quantities disagree. No automatic choice is possible.
review-choice_stock = Stock quantities differ. Compare the original cards before choosing.

# Button for selecting one number from a card.
review-choice_use = Choose

# Button on the selected source. Only clears this one field.
review-choice_clear = Clear selection

# Accessible button name. $action is the local choice or reset, $image identifies the source, $name the commodity and $field its value with unit.
review-choice_action = { $action } · { $image } · { $name } · { $field }

# A literal stock of zero is valid, a price of zero is not.
review-choice_zero = Choose a price greater than zero.

# The price input uses an adjacent aUEC/SCU unit. $name identifies the commodity.
review-working_price = Working price · { $name }

# The stock input uses an adjacent SCU unit. $name identifies the commodity.
review-working_stock = Working stock · { $name }

# Source of an observation. $page and $card are one-based positions, $name identifies the observed commodity.
review-card_position = Page { $page } · Card { $card } · { $name }

# $value is the unconfirmed price in local number formatting.
review-card_price = Price · { $value } aUEC/SCU

# $value is the unconfirmed quantity, including a literal zero.
review-card_stock = Stock · { $value } SCU

# Working status. $value is the code and, when available, the UEX name.
review-card_status = Status · { $value }

# Working status. $reason is the localised reason for an absent code.
review-card_status_issue = Status · { $reason }

# Status confirmation failed. $commodity is the UEX commodity ID.
review-status_save_failed = Could not save the status confirmation for commodity { $commodity }. Check the latest comparison.

# Announced while the local status confirmation is being saved.
review-saving_status = Saving status confirmation…

# $reason explains why no single price is displayed.
review-card_price_issue = Price · { $reason }

# $reason explains why no single quantity is displayed.
review-card_stock_issue = Stock · { $reason }

# Heading above the readings. Neither approval nor a prediction.
review-card_heading = Unconfirmed readings

# No commodity can be identified reliably.
review-card_unknown = Unidentified commodity

# A commodity name requires a choice. There is no preselection.
review-card_uncertain = Check the name

# There is no field observation.
review-card_missing = No reading

# Several text regions compete for a single field.
review-card_multiple = Multiple readings

# The field has a unit but its value is not legible.
review-card_unreadable = Unreadable

# An uncertain symbol, digit or extra numeric group requires review.
review-card_digits = Check the digits

# A price has unexpected decimal places.
review-card_precision = Check the decimal places

# A leading digit could be the currency symbol.
review-card_currency = Check the currency symbol
