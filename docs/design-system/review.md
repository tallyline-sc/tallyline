# Tallyline interaction review

> **Doc type:** Living reference — current. Last reviewed: 2026-12-28.

A player should be able to start locally, enter an observation, spot what needs checking and know what will happen on release. The main risks are confusing a UEX price with an observation, approving the wrong value and mistaking a queued report for an accepted one.

The review covers the [requirements](../plan/01-requirements.md#review-ui-ui), [decisions](../adr/0000-open-points.md), original briefs, token and state data, [component inventory](components.md), current desktop views and local [interactive specimen](README.md#explore-locally). It is an expert review with automated checks and a Windows spot check. It includes no participant study or certification.

Corrected 2026-12-12. [ADR-0016](../adr/0016-language-and-accessibility.md) makes accessible workflows and complete language packs mandatory from M1. The initial Windows spot check covered the English interface. Repeat the walkthrough with both bundled Fluent packs and all six sizes. Use the [acceptance protocol](accessibility-report.md#acceptance-protocol) and [release statement](accessibility-report.md#release-statement-template) to record remaining gaps.

## Findings and changes

| Priority | Observed risk | Applied change and evidence |
|---|---|---|
| High | In the first view, account controls and a test competed with starting locally. An empty cache gave little direction. | **Continue** remains the local route. Account setup and test preparation expand separately. Opening either has no submission effect. Closing the account panel masks entered secrets. Home directs the user to reference data or manual entry. See [shell tests](../../crates/ui/tests/shell_layout/). |
| High | A Draft could be hard to distinguish from another environment or trade side. A missing channel could look like missing data. | Keep the channel and Buy/Sell choices together and visible. First choose a channel explicitly, then show the last manual choice. A changed context goes through resolution and validation again. The search distinguishes an empty result from a list already added. See [manual entry tests](../../crates/ui/tests/manual_reports.rs). |
| High | A missing comparison had conflicting colour rules. A large deviation could resemble a request for help. Stale data and an unavailable percentage were ambiguous. | Use neutral dashed **No reference**, a distinct alert for major deviations, signed changes, the age of the actual prior and an explicit unavailable value. Keep the decision bound to the displayed value. See [review tests](../../crates/ui/tests/manual_review/). |
| High | F8 could move behind a confirmation. Long content competed with the actions at double zoom. | Keep navigation in the dialog while open, provide Page Up/Down for its contents and keep the value and actions reachable. Moving focus never confirms a price. |
| High | The queue could obscure a hold or offer an action after completion. A local job and a UEX row could look like the same event. | Separate action counts, waiting times in UTC and reasons for holds. Prefix external row states with **UEX**. Hide cancellation on completed work. See [queue tests](../../crates/ui/tests/submission_queue/). |
| High | The declared contrast set missed hover and outline combinations. The size tokens disagreed with the shell. | Corrected the dark and light hover mark and light minor outline. Added 18 declared pairs across the three themes, palette checks and minimum control sizes in [design system tests](../../crates/ui/tests/design_system.rs). See [measurements](accessibility-report.md). |
| Medium | A shared symbol could suggest Help when the task was to verify a reading. Small marks needed a check at fractional scales. | Use `help-circle` for Help and `eye-question` for a reading check. [ADR-0017](../adr/0017-tabler-outline-icons.md) adopts Tabler 3.58.0 while retaining IBM Plex Sans and JetBrains Mono NL. Compare shapes in the [offline preview](README.md#explore-locally) and verify legibility on the desktop separately. |
| Medium | A long navigation label clipped at desktop width. The glyph and label could act like separate targets. | **Queue and history** fits the sidebar. The page retains its full heading. One icon button has one hit area and focus stop. Check both the sidebar and narrow rail. |
| Medium | The export lacked labels, accessible wording, glyphs or token mappings and omitted workflow outcomes. | The [library](states.md) records 195 active states plus one retired ID. Each carries wording and colour roles. Three deliberately quiet defaults omit a glyph. The gallery separates retired entries. |

## How to read a report

1. **Orient.** The top bar shows the sending mode and destination. The game channel, terminal, side and observation time identify the Draft. Test is a sending mode. LIVE is a channel. Neither implies the other.
2. **Read.** Use IBM Plex Sans 3.006 for instructions and right-aligned JetBrains Mono NL 2.304 with adjacent units for values. Never prefill a new observation from UEX without an explicit action. Use one selection mark, a separate focus ring and room for the reason. Keep the surrounding surface quiet.
3. **Decide.** Show the count of required decisions separately from deviations and unreviewed fields. F8 and Shift+F8 move between required decisions. Keep a correction next to its input. Show why the value matters, then the action.
4. **Release.** Explain any remaining block, the exact attachment and destination. A queued job may still be waiting. After sending, show the result per row. An uncertain receipt calls for checking before another send.

### Reading and comparison are independent

The field outline and reading symbol describe recognition. The separate comparison area uses the reference, age, signed absolute and relative change and a Δ badge where applicable. A minor change asks for a cross-check. A major change on a sent field requires an explicit decision, including for a typed value.

| Reading | Equal | Minor | Major | No terminal prior |
|---|---|---|---|---|
| OK | Plain value | Cross-check | Confirm change | Show missing reference |
| Confirm | Check reading | Check reading and compare | Check reading and confirm change | Check reading and label source |
| Select | Choose a candidate | Choose and compare again | Choose and reassess before confirmation | Choose and check source |
| Correct | Enter a value | Enter and compare again | Enter and reassess before confirmation | Enter and check source |

Do not compute a change for an unreadable value. Reassess after input. For a missing terminal price show a separately labelled commodity average if available. Beyond twice the effective tolerance the average itself can trigger a major warning. Suppress stale minor emphasis, retain stale major confirmation and show **Reference outdated**. A zero denominator has no percentage. A confirmation clears its decision for that value only. A changed value, worse comparison or conflicting later capture requires review under [I2, I6 and I7](../plan/11-ddd-and-tdd.md). Never silently replace a user's correction. Bulk acceptance, where supported, must skip every required decision.

### Saved OCR values on Home

The [OCR panel](../../crates/ui/src/ocr_view.rs) keeps the manual editor separate. Up to five draft numbers appear at a time. Open one to read one commodity at a time with the price and stock stacked above their respective sources. Working values use the active language's numeric punctuation. A text label distinguishes manual input from a selected card. An unset field and zero have different text. Closing the panel leaves stored evidence unchanged. Local time, price, stock and status decisions do not submit the draft.

The [status disclosure](../../crates/ui/src/ocr_status.rs) lists only codes for the saved trading side. Each option shows its code and catalogue name. Mark the choice as user-entered and keep the SCU value independent. Preserve a missing code with a warning and a clear action. F8 visits status differences after stock, even when both numeric fields are empty.

Give each major deviation its own [confirmation action](../../crates/ui/src/ocr_confirmation.rs) beside its value. Show the exact value with its unit and the corresponding comparison. For a linked reading, wait for the masked price or quantity region. A typed reading carries its origin label. Focus **Cancel** when the dialog opens. On cancellation return focus to the trigger. On approval reveal the field and announce the save status. A conflict names the field and commodity and requests a fresh comparison.

Above the findings disclosure, show saved counts or an explicit unavailable state. Keep the saved side warning beside the selected commodity and include it in the price and stock descriptions. Names can come from the matching local UEX environment. Keep the numeric ID visible even if the name changes.

[Source inspection](../../crates/ui/src/ocr_panels.rs) starts with the page number, followed by a single button to show, hide or retry the selected page. Page navigation alone does not read a file. The location and shop each have a named group, an image description and independent zoom and pan controls. A missing pair leaves the text available. Changing the commodity or page hides the pair. Focus a linked field to highlight its source and show the enlarged detail. Keep a terminal size warning next to the original sizes even when the image is closed. Offer the size action on the verified original card. Show the selected sizes with their page and card, and use the minor deviation badge for a difference against a current reference. F8 visits the set after stock and status. Omitted sizes stay outside the deviation count.

### Masked OCR files in Diagnostics

The [local size check](../../crates/ui/src/panel_check.rs) has its own named region and action below the UEX connection test. Opening Diagnostics leaves the check idle. Keep missing and unmeasured entries in the summary above the three focusable totals. A zero count, an unavailable measurement and a failed check need distinct wording. The results describe file sizes only and stay outside the support export.

## Coverage and remaining work

| Requirements | Design contract and delivery boundary |
|---|---|
| R-UI-1, 2, 8, 10–13, 16 | Manual entry, references, review and submission have working native paths. Keep passive updates in the status area without moving focus. Treat service messages as bounded plain text. Persist unresolved issues. The dictionary also covers future capture states. |
| R-UI-3–6, 14 | The specimen demonstrates the visual distinction. Full OCR table, screenshot linkage, corner correction, bulk confidence and session flows remain product work. Keep screen order, focus the source region, use the [readable crop rule](tokens.md#rendered-checks) in details and confirmation and omit a crop column. Skip blocked Drafts in batch release and list their reasons. |
| R-UI-7, 17, 17a | Use 36 px comfortable or 28 px compact rows as minima. Allow content to grow. Preserve 24 × 24 targets, wrapping, keyboard operation and visible focus. Settings saves six combined sizes from 80% to 200%. Platform text scaling, configurable shortcuts, complete AccessKit semantics and native screen-reader access remain mandatory acceptance work. |
| R-L10N-1 | Switch between the bundled `en-GB` and `de-DE` packs during a pending decimal edit. Check the original text, precision, approval, focus and game language. Verify language fallback and both plural counts in the queue. Track offline user pack operations and recovery separately until available. |
| R-UI-9, 15 | Tray notifications are optional and must stay passive during play or unknown game state. Diagnostics should show the failing endpoint and safe next step, with secrets masked. Complete proxy and native acceptance remain open. |
| R-UI-18, 19 | Keep offline licence text readable and copyable. The complete Fan Kit unit stays visible at the approved placements, outside optional setup. No change to its artwork, wording or pinning. |
| R-MAN, R-CAP, R-SUB, R-VLM | Keep attached regions and the exact preview approval together. Group scan splits by source capture. Keep explicit cooldown choices distinct. Local AI hints cannot replace a decision. No remote-consent prompt. |

## Acceptance walkthrough

Use synthetic observations and a clean test profile. Stop before a service write. Record the platform, language, scale, theme, density, steps and first failure. Redact any evidence before sharing.

1. Start offline with an empty cache. Continue locally, open reference data and locate the unavailable state. Repeat with cached data. Expand and collapse setup, reopen it and check masking. No unexpected window or focus change should occur.
2. Use only Tab, Shift+Tab, arrows, Space, Enter and Escape where supported. Try a first manual report and a subsequent one. Change side and channel in a Draft. Check the saved context, updated references, validation and retained user input. Switch languages during an incomplete decimal edit, finish it with the original separator and check the exact value, unit and action label.
3. Compare equal, minor, major, absent, zero and outdated references. Ignore the colours and explain each next step from text and symbols. Use F8 in both directions. Open a confirmation, scroll it, cancel it and confirm the focus returns. Change the value and check its approval again.
4. Inspect offline, paused, cooldown, partial and uncertain results with fixtures. Distinguish the next automatic event from the next user action and a UEX row result. Check that background updates retain the current field.
5. Repeat in Dark, Light, Dark high contrast and Light high contrast. Native support for Light high contrast remains open. Test the comfortable and compact density settings at 800 × 640 before zoom and in a wide window. Save each of the six sizes from 80% to 200%, restart and return to 100% by keyboard. Check 100–250% OS scaling, mixed displays, reduced motion, greyscale and colour-vision simulations. Check [outline icons](tokens.md#interface-icons) at all three sizes. Verify that users can tell a reading check, a major change and a missing reference apart with colour removed. Check every focused action and its label against the viewport and sticky bars. Test Follow OS and manual overrides on Windows and Linux. Repeat with independent text scaling through 200% and reported platform scaling. Check vertical reflow at 320 logical px in both languages and with long translations. Record missing controls or signals.
6. Check keyboard and AccessKit actions, reading order, announcements and the structured image alternative. Use Narrator and NVDA on Windows and Orca on Linux with available testers before each release. Record every untested combination and known barrier.
7. Before 1.0, run usability studies including people who rely on assistive technology. Ask a first-time user to proceed without an account, identify a risky price and explain whether a queued report has reached UEX. Record mistaken affirmations, unassisted completion and backtracking. Treat any accidental release or inaccessible action as a stop condition.

## Standards used

R-UI-17 and R-UI-17a target WCAG 2.2 AA and the applicable provisions of EN 301 549 V4.1.1. [WCAG 2.2](https://www.w3.org/TR/WCAG22/) supplies the criteria for colour, contrast, text resizing, keyboard use, focus visibility and obstruction, target size, labels and errors. [WCAG2ICT](https://www.w3.org/TR/wcag2ict-22/) gives informative guidance for non-web software. The project keeps the 24 × 24 floor even where [2.5.8](https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html) allows exceptions. The 800 × 640 desktop decision alone cannot establish WCAG reflow compliance.

The [ISO 9241-110 overview](https://www.iso.org/standard/75258.html) frames the interaction review. [W3C cognitive accessibility guidance](https://www.w3.org/TR/coga-usable/) informs the short task paths and explicit recovery actions. The [APG grid pattern](https://www.w3.org/WAI/ARIA/apg/patterns/grid/) informs future keyboard behaviour. Native semantics need separate checks. The [DTCG modules](tokens.md#files) describe the source format. No ISO conformity claim or full WCAG assessment is made.
