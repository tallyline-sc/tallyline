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
