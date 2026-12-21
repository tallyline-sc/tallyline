# Workspace overview. Heading for the starting page after setup.
home-title = Workspace

# Workspace overview. $count selects the plural form and $number is the localised number of imported images.
home-imports =
    { $count ->
        [one] Review { $number } imported image
       *[other] Review { $number } imported images
    }

# Workspace overview. Local draft information has not arrived yet.
home-loading = Loading saved drafts…

# Workspace overview. No saved manual draft has a screenshot attached.
home-no_screenshots = No manual drafts with screenshots

# Workspace overview. First step when no cached terminals are available.
home-reference_hint = Refresh the terminal list for your game channel before entering prices.

# Workspace overview. Opens the reference browser to check or refresh the cache.
home-reference_action = Check reference data

# Workspace overview. Explains how to begin manual entry with cached data.
home-manual_hint = Choose a terminal and trade side to start a draft and attach a screenshot.

# Workspace overview. Guidance for local drafts without attachments.
home-resume_hint = Open a saved draft to attach a screenshot or start a new report.

# Workspace overview. Opens the editor for local Reports.
home-manual_action = Open manual entry

# Workspace overview. Heading for saved manual drafts with a local screenshot.
home-screenshots = Drafts with screenshots

# Workspace overview. The selected region still needs a private review or saved copy.
home-check_region = Review and save the screenshot region

# Workspace overview. A saved crop still has an unconfirmed file time.
home-check_time = Confirm the observation time

# Workspace overview. Only the local region and time are confirmed. No submission status is implied.
home-confirmed = Region and time confirmed

# Workspace overview. Switch reports in the editor when another context is active.
home-choose_draft = To switch drafts, open manual entry.

# Workspace overview. $report is the local number and $context identifies the channel, side and terminal.
home-draft = Draft { $report } · { $context }

# Workspace overview. The complete list is in the manual editor.
home-more_drafts = More drafts are available in manual entry.

# Workspace overview. Section containing the local OCR reports.
home-ocr_title = Saved OCR drafts

# Saved drafts. Expands the local draft selector.
home-ocr_merge_open = Compare saved drafts

# Saved drafts. Closes the local comparison.
home-ocr_merge_close = Hide draft comparison

# Saved drafts. Explains the read-only scope.
home-ocr_merge_scope = Compare saved values and check page order. Choose a draft for each difference before reviewing the merge.

# Saved drafts. Starts local measurement of the scrollbars on both drafts.
home-ocr_order_check = Check combined page order

# Saved drafts. Distinguishes track measurements from section coverage.
home-ocr_order_scope = Use the saved masked images to check for gaps. Check section headings separately.

# Saved drafts. A saved pair could not be verified or read.
home-ocr_order_failed = Could not check the page order. Check that the saved images are available and try again.

# Saved drafts. Describes only the track, not section continuity.
home-ocr_order_clear = The combined scroll track has no gaps.

# Saved drafts. Individual gaps are shown with the relevant page.
home-ocr_order_gaps = There are gaps in the combined scroll track. Review the pages below.

# Saved drafts. Missing positions prevent a completeness claim.
home-ocr_order_unknown = Some positions are unclear. Those pages appear last. Gaps cannot be ruled out.

# Saved drafts. This page is sorted by capture evidence only.
home-ocr_order_missing = Scroll position unavailable for this page.

# Saved drafts. Steps back through the combined list.
home-ocr_order_back = Previous combined page

# Saved drafts. Steps forward through the combined list.
home-ocr_order_next = Next combined page

# Saved drafts. $number is the current combined position among $total pages.
home-ocr_order_position = Combined page { $number } of { $total }

# Saved drafts. $number is the original page position within the named draft.
home-ocr_order_source = Source page { $number }

# Saved drafts. Moves forward through the other drafts.
home-ocr_merge_next = Next draft to compare

# Saved drafts. Moves back through the other drafts.
home-ocr_merge_previous = Previous draft to compare

# Saved drafts. $number is the current position among $total other drafts.
home-ocr_merge_candidate = Comparison draft { $number } of { $total }

# Saved drafts. Starts a comparison with local draft $report.
home-ocr_merge_ask = Compare with OCR draft { $report }

# Saved drafts. The displayed revision is stale.
home-ocr_merge_changed = A draft changed. Reopen the draft and compare again.

# Saved drafts. The pair is incompatible.
home-ocr_merge_grouping = Choose another draft with the same terminal, side, channel and target and separate source pages.

# Saved drafts. The fields could not be checked.
home-ocr_merge_unavailable = Could not compare these drafts. Check both drafts and try again.

# Saved drafts. $number counts source pages in the comparison.
home-ocr_merge_pages = Total source pages · { $number }

# Saved drafts. $time includes any local correction.
home-ocr_merge_earliest = Earlier observation · { $time }

# Saved drafts. At least one game version differs or is uncertain.
home-ocr_merge_version = Check the game versions before merging.

# Saved drafts. Only working values were compared.
home-ocr_merge_equal = The selected field values match.

# Saved drafts. Moves back one field.
home-ocr_merge_back = Previous difference

# Saved drafts. Moves forward one field.
home-ocr_merge_forward = Next difference

# Saved drafts. $number is the position among $total differing fields.
home-ocr_merge_position = Difference { $number } of { $total }

# Saved drafts. $value lists selected container sizes.
home-ocr_merge_sizes = Container sizes · { $value } SCU

# Saved drafts. $reason explains an absent selection.
home-ocr_merge_missing = Container sizes · { $reason }

# Workspace overview. Failure when loading the local list. The manual editor is independent.
home-ocr_list_error = The list of saved OCR drafts could not be read.

# Workspace overview. Button for one read-only report. $report is its local number.
home-ocr_open = Inspect OCR draft { $report }

# Workspace overview. Hides the saved report with the local number $report.
home-ocr_close = Close OCR draft { $report }

# Workspace overview. The report is missing, damaged or unreadable.
home-ocr_error = The saved OCR draft could not be opened.

# Workspace overview. Local read in progress.
home-ocr_loading = Reading saved fields…

# Workspace overview. List navigation. $number is the current page and $total is the number of pages.
home-ocr_page = Page { $number } of { $total }

# Workspace overview. Show the previous page of saved local reports.
home-ocr_previous = Previous OCR drafts

# Workspace overview. Show the next page of saved local reports.
home-ocr_next = More OCR drafts

# Workspace overview. Original evidence remains unchanged by local decisions.
home-ocr_scope = Original readings are read-only. Saving a decision here sends nothing to UEX.

# Workspace overview. $time is the formatted creation time, independent of the observation.
home-ocr_saved = Saved on { $time }

# Workspace overview. $time is the localised UTC time of the oldest image in the saved group.
home-ocr_observed = Oldest capture · { $time }

# Workspace overview. At least one capture in the saved group has an uncertain time.
home-ocr_time_check = One or more capture times still need checking.

# Saved OCR draft. The observation falls within the configured age limit.
home-ocr_fresh = The observation is within the age limit.

# Saved OCR draft. The user must decide whether the older observation still applies.
home-ocr_age_required = This observation exceeds the age limit. Confirm its age if the values still apply.

# Saved OCR draft. A prior confirmation no longer covers the observation.
home-ocr_age_expired = The age confirmation has expired. Confirm again if the values still apply.

# Saved OCR draft. The latest confirmation remains valid.
home-ocr_age_confirmed = Observation age confirmed.

# Saved OCR draft. $time includes the last UTC millisecond covered by the current confirmation.
home-ocr_age_until = Age confirmation valid until { $time }

# Saved OCR draft. Confirm the age without changing the observation time.
home-ocr_confirm_age = Confirm observation age

# Saved OCR draft. The worker has not yet acknowledged the local decision.
home-ocr_saving_time = Saving your decision…

# Saved OCR draft. The worker could not verify the decision.
home-ocr_time_failed = Could not verify the saved decision. Reopen this draft to check it.

# Saved OCR draft. $time is the localised UTC observation supplied by the user.
home-ocr_earlier = Your observation time · { $time }

# Saved OCR draft. Start editing the time without changing any source image.
home-ocr_change_time = Enter an earlier time

# Saved OCR draft. Leave the time editor and discard the unsaved input.
home-ocr_cancel_time = Cancel time change

# Saved OCR draft. Label for a UTC date and time accurate to the second.
home-ocr_time_input = Earlier observation time (UTC)

# Saved OCR draft. The parser accepts the English and German date formats.
home-ocr_time_format = Use YYYY-MM-DD HH:MM:SS. Saving clears any age confirmation. You can only move the time earlier.

# Saved OCR draft. Enter a real UTC calendar second before the current observation.
home-ocr_time_invalid = Enter a valid UTC time earlier than the current observation, e.g. 2026-01-31 14:30:00.

# Saved OCR draft. Apply the earlier time and recalculate game version evidence.
home-ocr_apply_time = Save earlier time

# Saved OCR draft. The typed time is beyond the hard age limit.
home-ocr_time_too_old = This time is too old for release. Saving it will permanently block release of this draft.

# Workspace overview. $channel and $environment identify the game channel and UEX target saved with the image.
home-ocr_target = Source at save time · { $channel } · { $environment }

# Workspace overview. The stored page had no game version at the time of saving.
home-ocr_version_missing = No game version was available when this draft was saved.

# Workspace overview. Saved captures disagree or a source needs review.
home-ocr_version_check = Check the report version. The saved times do not identify a single game version.

# Workspace overview. At least one saved label is missing.
home-ocr_version_unknown = A game version is missing from the saved evidence. Check the report before release.

# Workspace overview. $version is the common label across all sources.
home-ocr_version_saved = Saved report version · { $version }

# Workspace overview. $version is the common label with provisional evidence.
home-ocr_version_provisional = Provisional report version at save time · { $version }

# Workspace overview. The queue has no successful game version observation.
home-ocr_version_waiting = Waiting for version data for this environment.

# Workspace overview. The latest fetch returned no version for the frozen target.
home-ocr_version_unavailable = UEX has no published version for this environment. Release is blocked.

# Workspace overview. $version is the most recently observed label in the frozen UEX environment.
home-ocr_version_changed = Check the report version. UEX last reported { $version } for this environment.

# Workspace overview. $time is the localised UTC time of the reference check.
home-ocr_compared = Compared with local reference data at { $time }

# Workspace overview. Counts of prices and quantities. $compared includes equal values.
# $missing lacks a comparable reference, $inconclusive cannot be evaluated exactly and $unset has no selection.
home-ocr_coverage = Price and stock · Compared { $compared } · No comparable reference { $missing } · Inconclusive { $inconclusive } · Unset { $unset }

# Workspace overview. Open the original screenshot and catalogue findings.
home-ocr_findings = Show findings at save time

# Workspace overview. Collapse the findings for this draft.
home-ocr_hide_findings = Hide saved findings

# Workspace overview. The stored comparison is unavailable independently of current references.
home-ocr_no_catalogue = The catalogue could not be compared when this draft was saved.

# Saved OCR draft. $first counts goods without an observation and $second counts goods outside the selected side.
home-ocr_assortment = At save time · Not observed { $first } · Unlisted on this side { $second }

# Saved OCR draft. $number counts resolved goods where UEX listed none on this side.
home-ocr_empty_side = At save time · UEX listed no goods on this side · Resolved goods { $number }

# Saved OCR draft. $name is the saved side finding including the commodity and its UEX ID.
home-ocr_side_finding = At save time · { $name }

# Workspace overview. Show the previous page of saved findings.
home-ocr_previous_findings = Previous findings

# Workspace overview. Show the next page of saved findings.
home-ocr_next_findings = More findings

# Workspace overview. $number is the current page and $total is the number of pages of findings.
home-ocr_finding_page = Findings page { $number } of { $total }

# Workspace overview. $commodity identifies a commodity in UEX.
home-ocr_commodity = Commodity · UEX ID { $commodity }

# Saved OCR draft. $commodity is the UEX ID. The draft keeps original sizes for inspection only.
home-ocr_sizes_omitted = Container sizes for commodity { $commodity } · Not sent – no sizes adopted

# Original card. $number is the positive terminal limit from the local UEX data, in SCU.
home-ocr_size_limit = Check the sizes. The local terminal limit is { $number } SCU.

# Saved OCR draft. $first identifies one area of $second image regions for the same amount.
home-ocr_area = Area { $first } of { $second }

# Saved OCR draft. Introduces possible amounts that have not been accepted.
home-ocr_possible = Possible values

# Workspace overview. One-based source positions. $first is the image page and $second the original card.
home-ocr_source = Page { $first } · Card { $second }

# Workspace overview. Field origin for a typed value.
home-ocr_typed = Entered manually

# Saved OCR draft. A selected literal amount has no calibrated confidence score.
home-ocr_unassessed = Recognition confidence not assessed. Check the original.

# Saved OCR draft. Two or more distinct amounts on a read-only original card.
home-ocr_alternatives = Compare the possible readings.

# Saved OCR draft. Zero is valid for stock only.
home-ocr_zero_price = Correction required. The price must be greater than zero.

# Saved OCR draft. The original amount is missing or unreliable.
home-ocr_read_error = Correction required. Check the original.

# Saved OCR draft. No amount was chosen for this working field.
home-ocr_correction = Correction required. No working value selected.

# Workspace overview. An unresolved field is distinct from a selected zero.
home-ocr_unset = No value selected

# Workspace overview. The report has no resolved commodity rows.
home-ocr_no_rows = No commodity rows have been selected.

# Workspace overview. $number is the selected row position and $total is the number of resolved rows.
home-ocr_row = Commodity { $number } of { $total }

# Workspace overview. Show the previous resolved row in this saved report.
home-ocr_previous_row = Previous commodity

# Workspace overview. Show the next resolved row in this saved report.
home-ocr_next_row = Next commodity

# Workspace overview. Select the preceding capture without reading its file.
home-ocr_previous_source = Previous source page

# Workspace overview. Select the following capture without reading its file.
home-ocr_next_source = Next source page

# Workspace overview. $number is the selected capture and $total is the number of sources.
home-ocr_source_position = Source page { $number } of { $total }

# Workspace overview. Expand the readings of all complete cards on the selected source page.
home-ocr_cards = Show original cards

# Workspace overview. Collapse this source page’s saved readings.
home-ocr_hide_cards = Hide original cards

# Workspace overview. Separate the original readings from chosen values.
home-ocr_card_scope = These readings include excluded cards. Show the masked page to inspect each field.

# Saved card. $commodity identifies the UEX commodity for this choice.
home-ocr_use_price = Use this price for commodity { $commodity }

# Saved card. $commodity identifies the UEX commodity for this choice.
home-ocr_use_stock = Use this stock for commodity { $commodity }

# Saved draft. Use all sizes on this original card for the UEX commodity ID $commodity.
home-ocr_use_sizes = Use these container sizes for commodity { $commodity }

# Shows status codes for the current trading side. $commodity is the UEX commodity ID.
home-ocr_edit_status = Choose status for commodity { $commodity }

# Collapses the choices without changing the saved status. $commodity is the UEX commodity ID.
home-ocr_hide_status = Hide status choices for commodity { $commodity }

# Removes only the status. $commodity is the UEX commodity ID.
home-ocr_clear_status = Clear status for commodity { $commodity }

# Saved draft. Remove the size selection for the UEX commodity ID $commodity.
home-ocr_omit_sizes = Omit container sizes for commodity { $commodity }

# Saved draft. $commodity is the UEX ID, $sizes lists capacities in SCU and $source identifies the original page and card.
home-ocr_selected_sizes = Container sizes for commodity { $commodity } · { $sizes } SCU · { $source }

# Saved card. $commodity identifies the UEX commodity for this choice.
home-ocr_price_source = Current price source for commodity { $commodity }

# Saved card. $commodity identifies the UEX commodity for this choice.
home-ocr_stock_source = Current stock source for commodity { $commodity }

# Saved draft. $commodity identifies the UEX commodity being edited.
home-ocr_edit_price = Edit price for commodity { $commodity }

# Saved draft. $commodity identifies the UEX commodity being edited.
home-ocr_edit_stock = Edit stock for commodity { $commodity }

# Saved draft. $commodity identifies the UEX commodity being edited.
home-ocr_new_price = Price for commodity { $commodity }

# Saved draft. $commodity identifies the UEX commodity being edited.
home-ocr_new_stock = Stock for commodity { $commodity }

# Saved draft. Change only the working value of the selected field.
home-ocr_edit_hint = Enter a value or empty the field to clear it. The original card stays unchanged.

# Saved draft. Change only the working value of the selected field.
home-ocr_save_amount = Save working value

# Saved draft. Change only the working value of the selected field.
home-ocr_clear_amount = Clear working value

# Saved draft. Change only the working value of the selected field.
home-ocr_cancel_amount = Cancel edit

# Saved card. $commodity identifies the UEX commodity for this choice.
home-ocr_source_failed = Could not verify the saved choice for commodity { $commodity }. Reopen the draft to check it.

# Workspace overview. Previous complete card on this source page.
home-ocr_previous_card = Previous original card

# Workspace overview. Next complete card on this source page.
home-ocr_next_card = Next original card

# Workspace overview. $number counts complete cards on this page. $total is their total.
home-ocr_card_position = Original card { $number } of { $total }

# Workspace overview. $commodity is the numeric UEX ID found for the name.
home-ocr_original_id = UEX ID { $commodity }

# Workspace overview. $commodity was selected manually from multiple possible names.
home-ocr_selected_id = Selected UEX ID { $commodity }

# Workspace overview. $number is the position of the masked source to read.
home-ocr_show_source = Show masked page { $number }

# Workspace overview. $number is the position of the source to hide or stop waiting for.
home-ocr_hide_source = Hide masked page { $number }

# Workspace overview. $number is the position of the source to request again.
home-ocr_retry_source = Retry masked page { $number }

# Workspace overview. Pending local source read.
home-ocr_loading_source = Loading masked panels…

# Workspace overview. Saved values remain usable after a failed source read.
home-ocr_missing_source = Masked panels are unavailable. The field values are still visible.

# Workspace overview. Announce the selected source without moving focus.
home-ocr_source_ready = Masked location and shop panels loaded.

# Saved drafts. Opens a preview without writing.
home-ocr_split_open = Split OCR draft

# Saved drafts. Explains the chronological partition and shared goods.
home-ocr_split_scope = Keep the earliest captures here and move the rest to a new local draft. Selected values follow their source page. For goods on both sides, typed values and status stay here.

# Saved drafts. Moves the boundary earlier.
home-ocr_split_less = Keep one fewer capture

# Saved drafts. Moves the boundary later.
home-ocr_split_more = Keep one more capture

# Saved drafts. $number is the current boundary among $total possible boundaries.
home-ocr_split_position = Split point { $number } of { $total }

# Saved drafts. $number captures stay in the original out of $total captures.
home-ocr_split_count = Keep { $number } of { $total } captures in this draft.

# Saved drafts. $number is the original page immediately before the cut.
home-ocr_split_last = Last page kept · Source page { $number }

# Saved drafts. $number is the original page immediately after the cut.
home-ocr_split_first = First page moved · Source page { $number }

# Saved drafts. Explains review consequences before saving.
home-ocr_split_review = Both drafts retain any earlier time you entered. Review age, sections, clipped goods and catalogue again. Group hints cannot be assigned to pages. Nothing is sent.

# Saved drafts. Commits the selected split.
home-ocr_split_save = Save as two drafts

# Saved drafts. Dismisses the preview.
home-ocr_split_cancel = Cancel split

# Saved drafts. Local save in progress.
home-ocr_split_saving = Saving both drafts…

# Saved drafts. Manual retry is available.
home-ocr_split_failed = Could not split the draft. Check the saved images and try again.

# Saved drafts. Another attempt requires a fresh read.
home-ocr_split_stale = The draft changed or expired. Reopen it before splitting.

# Saved drafts. $report is the new local draft number.
home-ocr_split_done = Created OCR draft { $report }. Review both drafts separately.

# Saved drafts. $report identifies the draft supplying this field, including an empty field.
home-ocr_combine_use = Use value from draft { $report }

# Saved drafts. $report is the only draft containing this good.
home-ocr_combine_unique = Only draft { $report } contains this commodity. Its values stay selected.

# Saved drafts. $report supplies this one field.
home-ocr_combine_selected = Selected draft { $report }

# Saved drafts. Explicit choice even for a missing selection.
home-ocr_combine_choose = Select a source for this field. Choosing an empty field clears the value.

# Saved drafts. Opens a separate confirmation once all differences are resolved.
home-ocr_combine_review = Review merge

# Saved drafts. Leaves the confirmation without saving.
home-ocr_combine_back = Back to differences

# Saved drafts. $report is removed from the list. $context names the surviving draft.
home-ocr_combine_summary = Draft { $report } will close. All source pages move to draft { $context }.

# Saved drafts. Consequences of a confirmed local merge.
home-ocr_combine_scope = Only the selected working values remain. Original cards stay available. Check age, game version, sections and catalogue again. Nothing is sent.

# Saved drafts. $report is the surviving draft.
home-ocr_combine_save = Merge into draft { $report }

# Saved drafts. Retry needs another explicit command.
home-ocr_combine_failed = Could not merge. Check the saved images and try again.

# Saved drafts. One local transaction is pending.
home-ocr_combine_saving = Merging drafts…

# Saved drafts. $report is the surviving draft.
home-ocr_combine_done = Merged into OCR draft { $report }. Review the combined draft.

# Saved drafts. The worker refused a merge of expired or invalid drafts.
home-ocr_combine_invalid = Cannot merge these drafts. Check the 24-hour limit and reopen both drafts.

# Saved OCR draft. $version was observed near the capture and is still published.
home-ocr_version_use = Use game version { $version } for this draft

# Saved OCR draft. $version is the confirmed choice for this publication.
home-ocr_version_selected = Selected report version · { $version }

# Saved OCR draft. $version is the latest published label in the frozen environment.
home-ocr_version_obsolete = The current version, { $version }, does not match the capture times. Release is blocked.

# Saved OCR draft. $version is the provisional label verified by a later fetch.
home-ocr_version_resolved = Version confirmed by later observations · { $version }

# Saved OCR draft. Explain the scope of a version decision.
home-ocr_version_choice = Check the capture times before choosing. This applies to the whole draft and leaves the original readings unchanged.

# Saved OCR draft. Pending local decision.
home-ocr_version_saving = Saving the game version locally…

# Saved OCR draft. Failed or outdated choice.
home-ocr_version_failed = Could not save the game version. Check the draft and version history again.
