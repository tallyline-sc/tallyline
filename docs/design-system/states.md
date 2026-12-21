# States: from the domain to the screen

> **Doc type:** Living spec — current. Last reviewed: 2026-12-13.

Corrected 2026-12-12. The [state dictionary](../../ui/design-tokens/states.json) has 196 stable IDs in 23 groups. Of these 195 are active. The retired remote-consent ID remains for compatibility. See [domain terms](../plan/11-ddd-and-tdd.md) and the [interaction review](review.md). The catalogue includes future capture and AI patterns. [Component adoption](components.md#review-workflow-acceptance) records the current desktop coverage and outstanding checks. JavaFX mappings and SP-9 are historical. [ADR-0017](../adr/0017-tabler-outline-icons.md) supplies the icons for the stable IDs.

## Rules

- Mark meaningful changes with an icon and text as well as a token colour. Keep `confidence-ok`, `deviation-equal` and `affinity-empty` visually quiet. UI code receives the domain decision and never invents thresholds.
- Use the stable ID, contextual label and accessible wording. The dictionary describes the template. Resolve ‘same as label’ to the actual label and substitute values. Keep domain state IDs stable across translations. Use the [typed message ID](../../crates/ui/src/catalogue/message.rs) for each contextual label in [both Fluent packs](../../crates/ui/languages/).
- **Reference outdated** is a modifier, not a level: with it, a minor deviation is shown like equal, a major deviation is never lowered and still needs a confirmation, and "no reference" stays ([07](../plan/07-ocr-concept.md) §2.6). The default staleness limit is UEX's `commodity.ttl` (15 days at the 2026-10-09 verification) with a 15-day fallback (R-UI-11).
- **Unreviewed** follows its definition in 11 §A1: a counter and a row marker (`circle`), never a gate; F8 does not jump to it. The system files it under "Row markers and counters".
- **Needs confirmation** marks every case that blocks release and drives the row marker, the F8 targets and the counters. An optional value that fails its checks is `field-not-sent` and never sets it; that includes container sizes the game log contradicts (`gamelog-sizes-inconsistent`).
- UEX's own per-row statuses always carry the prefix "UEX:", so they never read as a report or job state. Only consolidated, declined and expired are final; whether a row can be withdrawn comes from UEX's `is_editable`, never from the status.
- Use distinct symbols within each group, including the 17 block reasons. **Withdraw row** uses `arrow-back-up` and a withdrawn row uses `file-minus`. Select the [state-specific symbol](../../ui/design-tokens/states.json) before considering any generic mapping.
- Test and production are shown in the shell of every view and on report and history rows; their tokens (`env-test-*`, `env-production-*`) stay outside the critical family.

## Language and announcements

[ADR-0016](../adr/0016-language-and-accessibility.md) applies to all visible and spoken UI text. Use stable typed Fluent IDs, a complete `en-GB` source with translator comments on context and variables, and complete `de-DE` translations. A change of meaning gets a new ID. Keep each sentence and its plural variants together. Use sentence case in British English, active verbs and the same domain terms across views. Other languages follow their own orthography.

For the queue summary, [`queue-overview`](../../crates/ui/languages/en-GB/queue.ftl) chooses singular and plural for `$rows` and `$attempts` independently and places the formatted `$time` in context. [`review-elapsed`](../../crates/ui/languages/en-GB/review.ftl) uses `$unit` and `$count` for elapsed time.

The [settings messages](../../crates/ui/languages/en-GB/settings.ftl) name the affected `$setting` and its `$default`. For scale, SCU thresholds and maximum observation age, `settings-invalid_number` also shows the rejected decimal `$rejected` with its unit. Only [bounded numeric values](../../crates/ui/src/catalogue/invalid_setting.rs) from these fields reach the display. Use `settings-invalid_value` for all other cases. Keep internal keys, paths, arbitrary text and credentials out of the message.

- Name the action and its object, especially what will be removed. Use an ellipsis only when another input is required. Labels remain visible beside examples. Links identify their destination. Describe errors beside the affected item with the cause when known and a way to recover.
- Derive the accessible name and visible label from the same message. Give the consequence in both a confirmation and its action. Expose a distinct role, icon, environment and position for consequential controls. Translation cannot change the command, enablement, recipient, mode or approval.
- Present numbers, dates, times and units using the chosen pack’s conventions. Keep values and units together with non-breaking spacing where appropriate. Preserve exact decimal values, signs, precision, SCU and aUEC. Keep wire data, identifiers, entered text and game recognition rules independent of the UI locale.
- Keep the R-UI-19 logo, its accessible name “Made By The Community” and both prescribed English notices together and verbatim. Exclude them from user overrides. Leave third-party licence texts intact.
- Announce meaningful transitions once. Use polite updates for progress milestones, reference age, queue outcomes and changes to required decisions. Reserve interruption for urgent consequences requiring immediate action. Include the affected item, outcome and safe next step. A sent request alone establishes no acceptance. Keep the latest state reachable after speech ends.
- Exclude credentials, private paths, raw capture content and diagnostic payloads from live announcements, labels and descriptions. Expose masked input as protected. A user can inspect their own focused review data through the same deliberate actions and privacy boundaries as on screen.

## Action and privacy rules

- **Field decisions.** Keep recognition confidence on the icon and field outline, deviation on the fill and Δ badge, and keyboard focus on a separate visible ring. Use minor yellow, major orange and the neutral dashed no-reference treatment (O-83 D7). Selection uses a tint and leading bar. None of these layers may hide another.
- **Bulk actions.** “Accept all confident” covers only OK fields with equal or minor deviation and no required decision. “Release all ready” uses the full domain gate and lists every reason for skipping a report. A missing preview confirmation on any required crop blocks release with that evidence. Changed source or geometry invalidates the preview. Neither bulk action supplies missing approvals.
- **Row withdrawal.** Name the submission and row in each action. Pair progress, confirmed removal, consolidation, failure and uncertainty with text and a status symbol. Keep the latest result in a polite live region. Keep hold recovery separate from retry. Show the original refusal as history after a successful check.
- **Passive changes.** Keep changed states in persistent text and expose the matching accessible description and announcement. Coalesce repeated progress updates. Never move focus, open dialogs, expand panels, restore a window or scroll the editor in response to a background result. Test an update while typing and while a confirmation is open (R-UI-16, R-UI-17a).
- **Staff notices.** Show one line of UEX staff guidance in the bottom status area on every page. In Manual capture and the Report editor, wrap the guidance for the mapped report environment in a separate banner. Omit blank messages and limit all views to the first 280 Unicode characters. Treat markup and URLs as inert text (O-100).
- **Clipboard.** The opt-in monitor screens images in bounded memory. Only positive terminal identification permits intake. A rejected or uncertain image contributes at most a count. Never display or retain its content, identity or recovery action. Explicit paste and drop retain manual recovery under R-OCR-16.
- **Local AI.** Retire the exported `ai-consent-pending` state for remote inference. Refuse remote or unproved execution before sharing a crop. Use `ai-remote-host` only for refusal or discarded responses. Pause AI with a safe Settings action on missing or changed profiles. For security-admitted profiles without accuracy evidence, label the missing evaluation, offer a one-off request and require confirmation for each AI reading or repair. Explain why automatic rechecks and Always are unavailable (O-59). Keep optional model acquisition distinct from inference under ADR-0013. Show sources, disclosed metadata, storage and transfer estimates before an explicit request, then progress, cancellation and supported resume. Never surface prompts, answers, raw logs or secrets in queue notices.

## Field level

The symbol indicates the next check. Keep its label visible. Use `eye-question` to check a reading, `arrow-fork` to choose between readings and `edit` to correct a value. Keep `pencil` for a user-entered value. The comparison area uses `arrows-right-left` for a minor deviation, `alert-octagon` for a major deviation and `database-question` for a missing reference. Age is a separate `history` marker.

The "JavaFX" column in this and the next section is the superseded CSS mapping (ADR-0005 D6); the state ids in the first column are the stable keys.

| State id | JavaFX | Plan source |
|---|---|---|
| `confidence-ok` | none (level OK has no marking in cells) | 07 §2.6 |
| `confidence-confirm` | `:confidence-confirm` | 07 §2.6, R-UI-4 |
| `confidence-select` | `:confidence-select` | 07 §2.6, I2 |
| `confidence-correct` | `:confidence-correct` | 07 §2.6, I2 |
| `user-entered` | `:user-entered` | 11 §A1 "Origin" |
| `confirmed` | `:confirmed` | I3 |
| `needs-confirmation` | `:needs-confirmation` | 02 §7, I2 |
| `deviation-equal` | none | 07 §2.6 |
| `deviation-minor` | `:deviation-minor` | R-UI-10 |
| `deviation-major` | `:deviation-major` | R-UI-10, R-UI-12 |
| `no-reference` | `:no-reference` | R-UI-10 |
| `reference-outdated` | `:reference-outdated` | R-UI-11, 07 §2.6 |

**Additions to 02 §7** (decided 2026-10-09 by @greluc, checkpoint B):

| State id | Pseudo-class | Why |
|---|---|---|
| `double-confirmed` | `:double-confirmed` | OCR and AI agree (07 §2.7); a subtle border and icon distinct from `:confirmed` |
| `deviation-worsened` | `:deviation-worsened` | I6: a confirmation was revoked because the deviation worsened |
| `superseded-conflict` | `:confirmation-suspended` | I7: a confirmation is suspended by a conflicting reading |
| `ai-hint` | `:ai-hint` | 07 §2.7: a differing AI reading that never overwrites |
| `field-not-sent` | `:not-sent` | 11 §A1 "Mandatory field": an optional value that failed its checks is not sent and does not block |
| `superseded-later-reading` | none; `:confidence-confirm` with the reason as text | 07 §2.5b |

**Historical JavaFX selection and focus finding (SP-9).** in cell-selection mode the focused cell gets `:focused` (never `:focus-visible`), but rows never get `:selected`; in row-selection mode the row gets `:selected`, but no cell gets `:focused`. The design needs both a focused cell and a selected row, so the table runs in cell-selection mode and the row receives the pseudo-class `:row-selected` from the selection model (02 §7, decided 2026-10-09).

**`:needs-confirmation`** covers the I2 cases, a confirmation revoked by a worsened deviation (I6), a confirmation suspended by a conflicting reading (I7), an unexpected commodity (R-UI-12) and a row flagged "newer observation already sent" (R-VAL-8); all of them already block release (02 §7, decided 2026-10-09).

## Row level

| State id | JavaFX | Plan source |
|---|---|---|
| `unreviewed` | row pseudo-class `:unreviewed` | 11 §A1 "Unreviewed" |
| `row-excluded` | row style class `tl-state-row-excluded` | 02 §3 |
| `not-observed` | row style class (NotObservedRow) | 11 §A1, R-VAL-5 |
| `marked-missing` | row style class (MissingRow) | 11 §A1, R-VAL-5 |
| `unexpected-commodity` | row style class plus the finding | 11 §A1, R-UI-12 |
| `possibly-incomplete` | report notice | 07 §2.5b |
| `section-not-visible`, `section-unsupported` | report notice | 07 §2.5b |
| `newer-observation-sent` | row pseudo-class `:newer-observation-sent`, plus `:needs-confirmation` | R-VAL-8 |

## Workflow states

Group by the task the user is doing. Show a short summary in the shell and the full reason and available actions where the user can act. In egui each widget draws the relevant state. The groups below overlap where the same ID occurs in more than one context.

| Group (`states.json`) | Ids | Plan source |
|---|---|---|
| Report state | 21 (`report-*`) | 02 §3 `ReportState`, Draft sub-states R-UI-1, `report-partly-withdrawn` I4, `report-split` 02 §3, `report-possibly-received` R-SUB-9 |
| Job | 19 (`job-*`) in total. Of these, `job-next`, `job-waiting-row-budget` and `job-waiting-retry-time` are defined in the queue group. A report whose job is queued, next or sending reads "Queued", one waiting for its cooldown "Waiting for cooldown", never "Released" | 02 §6, R-SUB-2 |
| Queue | 8 `queue-*` holds and pauses including upgrade, key re-check and unknown quota reset | R-SUB-11, R-SUB-5 |
| Account | `account-*` (6), `key-*` (5) | R-API-4, R-SUB-11 |
| UEX row lifecycle | `uex-*` (11) | R-SUB-4, 06 "Reading, correcting and withdrawing reports" |
| Report-ID mapping and withdrawal | `mapping-*` (4), `row-withdraw*`, `row-withdrawn`, `row-already-consolidated` | R-SUB-9, I4 |
| Capture | `capture-*` (10), among them `capture-waiting-version-data` and `capture-ready` ("Ready to scan") | R-CAP-1c, R-CAP-1d, R-UI-13, R-OCR-8, R-OCR-16 |
| Capture intake (files set aside, not captures) | `intake-*` (8): HDR, HDR container, SDR copy used, decode failed, file too large, too many pixels, colour profile too large, skipped after a crash | R-CAP-8, R-CAP-1d |
| Folder | `folder-*` (7), among them `folder-polling` | R-CAP-1e |
| Release split and returns | `release-split` groups by source capture. Container sizes stay with each row. The manual report stays together. A user-requested cooldown split has its own job state. Also `returned-*` (10) and `observation-time-adjusted` | 02 §3, R-SUB-7, R-SUB-11 |
| Game, game version, game log | `game-*` (3), `game-version-*` (4), `gamelog-*` (6) | 02 §4b, R-CAP-3b, R-OCR-20 |
| Faction affinity, staff notice | `affinity-*` (2), `staff-notice` | R-SUB-13, R-UI-8 |
| AI and AI jobs | 13 settings and availability IDs including the retired `ai-consent-pending`. Nine job and queue IDs. `ai-remote-host` denotes refusal. `ai-pull-progress` is conditional. Local inference only. Never offer remote consent. | R-VLM-1…12, 02 §4b, ADR-0012, ADR-0013 |
| Connection and mode | 11 connection ids, `env-test`, `env-production`, `env-other-channel` | R-UI-8, R-SUB-8, R-CAP-10 |
| Generic feedback | `feedback-*` (6) | — |

## Historical design defects

Corrected 2026-12-12. This table records the 2026-10-09 export. References to JavaFX spikes and historical release grouping belong to that export. The workflow rules above and current requirements govern the desktop application.

Found when version `1791537441-68f0` was checked against its brief and the plan on 2026-10-09 (1–16), and when version `1791541897-0513` was checked on the same day (17–18). They go back to Claude Design or to @greluc; the repository does not patch the design silently. A closed defect keeps its row with the version and the check that closed it.

| # | Defect | Plan | Status |
|---|---|---|---|
| 1 | "UEX: approved" is shown as final and "not editable" | Final UEX statuses are consolidated, declined and expired; editability comes from `is_editable` (R-SUB-4, 02 §6) | Closed 2026-10-09 in `1791541897-0513`: "UEX: approved" is not final ("still checked for changes"), and withdrawal follows UEX's "editable" flag |
| 2 | Combination case 13 (confirmation revoked, now "no reference") cannot occur: a move to no reference is never "worse" | 07 §2.6 `isWorseThan`; the case came from the update brief, not from the plan | Closed 2026-10-09 in `1791541897-0513`: the case is removed, and the matrix lists a revocation by a move to "no reference" under "never show" |
| 3 | The staff notice is a banner only in the report editor and manual capture, and "Show full notice" opens the uncapped text | R-UI-8, 02 §7, O-100: in the global status area, length-capped | Decided 2026-10-09 (R-UI-8). Closed 2026-10-09 in `1791541897-0513`: a short form in the StatusBar of every view plus a banner in the report editor and Manual capture, cut after 280 characters, no "Show full notice" |
| 4 | `gamelog-sizes-inconsistent` sets the gate marker | Container sizes are optional: a failing set is "not sent" and does not block (11 §A1); R-OCR-20 makes a contradiction `Ambiguous` | Closed 2026-10-09 in `1791541897-0513`: the state is `field-not-sent` (`cancel_schedule_send`, `neutral-*`), never sets the gate marker |
| 5 | The release-split sample counts 11 rows in three parts and ignores the row without a size set | A row without a sent set goes into its own part without the field (02 §3) | Closed 2026-10-09 in `1791541897-0513`: four parts, the row without sizes in its own part; one leftover is defect 18 |
| 6 | Reports whose job is sending, next or waiting for cooldown are labelled "Released" | Those jobs belong to a `Queued` or `WaitingForCooldown` report (02 §6) | Closed 2026-10-09 in `1791541897-0513`: "Queued" while the job is queued, next or sending; "Waiting for cooldown"; never "Released" then |
| 7 | "Queue held – UEX API changed" has no "retry now" | R-SUB-11: until an app update or the user's "retry now" | Closed 2026-10-09 in `1791541897-0513`: the label ends "· Retry now" |
| 8 | A failed AI job uses the critical tone | 02 §4b: the report keeps its OCR result and the queue row shows an info note | Closed 2026-10-09 in `1791541897-0513`: "AI could not read it – … OCR result kept", `report_off`, `info-*` |
| 9 | One "Reference outdated after 7 days" example remains (Panel preview) | 15-day default (R-UI-11) | Closed 2026-10-09 in `1791541897-0513`: no outdated example under 15 days remains in the system or the boards (text search) |
| 10 | Glyphs still repeat inside a group: `help` six times in the block-reason list, `schedule` four times, `visibility_off` twice; `swap_horiz` for both superseded states; `undo` for the withdraw action and its result; "newer observation already sent" uses `schedule` as a block reason and `upcoming` as a row flag | The design's own rule: distinct within each group | Closed 2026-10-09 in `1791541897-0513`: 17 distinct block-reason glyphs, `timeline` for the later reading, `settings_backup_restore` for a withdrawal result, `upcoming` for both uses of "newer observation already sent", a glyph per job state; no group in `states.json` repeats a glyph (script check) |
| 11 | Findings severity still files Ambiguous, a repair without a witness, UnvalidatedGameVersion and UnexpectedCommodity as blocking/critical | The confidence ladder makes them select- or confirm-level (07 §2.6) | Closed 2026-10-09 in `1791541897-0513`: only Unreadable and TextTooSmall are critical; Ambiguous is select level; the others confirm level; OutOfTolerance uses the deviation families |
| 12 | The detail-strip crop is bounded by box height (32–96 px), not by digit size; under 1:1 a small-text capture shows digits at or below body-text size | R-UI-3 "readable size"; R-OCR-17 | Decided 2026-10-09 (R-UI-3). Closed for the design 2026-10-09 in `1791541897-0513`: whole-number nearest-neighbour scale until the digits' cap height is at least twice the body text's, in the DetailStrip, the Main board and the deviation dialog; `size-crop-detail-*` removed ([tokens.md](tokens.md), "Readable crop"). The JavaFX spike is still open |
| 13 | StatusBar and TopBar previews do not show the queue-wide holds, the app-token pause or the staff notice; the Settings board has no "UEX account" section with the app-token field | 02 §7 status area, R-API-4 | Closed 2026-10-09 in `1791541897-0513`: the StatusBar, TopBar and shell boards show holds, pauses and the staff notice; board 9b SettingsAccount has the account section |
| 14 | `PossiblyAlreadyReceived` (R-SUB-9), the capture label "waiting for the first UEX version data" (R-UI-13), the folder status "polling active" (R-CAP-1e) and specific labels for the return reasons `TOO_MANY_ROWS`, `TERMINAL_NOT_FOUND` and `RESTART` are missing | — | Closed 2026-10-09 in `1791541897-0513`: `report-possibly-received`, `capture-waiting-version-data`, `folder-polling`, `returned-too-many-rows`, `returned-terminal-not-found`, `returned-restart` |
| 15 | The capture label "Ready" collides with the report label "Ready" in the same queue list | — | Closed 2026-10-09 in `1791541897-0513`: "Ready to scan" (`check`) |
| 16 | `README.md` of the system still calls "unreviewed" a proposal | Decided 2026-10-09 (11 §A1) | Closed 2026-10-09 in `1791541897-0513`: "Unreviewed" is a listed domain term and has its own section |
| 17 | `capture-ready` and `capture-refinery` lost their own table rows: they appear only in the capture summary line, without tokens or accessible text (`68f0` had `neutral-*` and "Capture ready to scan"); the refinery label reads "scan result: Refinery terminal – not supported" with a description folded into the label | Every state has a label, an icon, tokens and an accessible text (R-UI-4) | Closed 2026-10-09 in `1791542897-a5d3`: a new section "Capture states before and after the scan" gives `capture-waiting-version-data`, `capture-ready`, `capture-refinery` and `folder-polling` their own rows with `neutral-*` and an accessible text; the refinery label is "Refinery terminal – not supported" |
| 18 | The ReleaseSplitNotice README gives the accessible name "Will be sent as 3 reports", while its preview and the boards say four | Defect 5 | Closed 2026-10-09 in `1791542897-a5d3`: the README says "Will be sent as 4 reports" |

## Release update states (2026-11-01)

The desktop shell draws release status with normal token-backed text and controls. A newer standard release has a persistent bordered notice with a version label, **Open release notes** and **Dismiss update notice**. Settings shows a distinct text status for not checked, no newer release and unavailable; none relies on colour alone. The setting is a labelled checkbox, off by default, and changes only after a successful save. Results never select another view, open a modal, request focus or change window state (R-UI-16). Dismissal waits for successful persistence and survives restarts; the same release stays hidden, while a different newer release can appear. A known available release survives unavailable checks and restarts without another request.

## Settings control names (2026-11-01)

The Game channel directory text input is associated with its visible catalogue label for accessibility metadata. The critical drawn Settings flow checks the input role and that exact name; upgrading the harness keeps its accessible-name validation enabled (R-OCR-20, R-UI-17a).

## Reference browser states (2026-11-01)

The reference browser uses normal token-backed labels and controls in every theme. Global text identifies the mapped UEX environment, an empty cache, usable cached data or offline retained records, with a separate static refresh label. Endpoint ages distinguish missing data from an unknown age after a reversed clock. Search fields have explicit accessible label associations and stable widget IDs so background status changes preserve keyboard focus. Terminal and commodity rows expose their UEX IDs alongside display text; selection never depends on colour alone. Channel mapping is independent of the optional witness and remains unchanged until persistence succeeds (R-CAP-3a, R-UI-8, R-UI-13, R-UI-16, R-UI-17).

The shell shows one copy of reference status in every view, including the parameter endpoint age. The global staff summary follows the reference browser’s channel. The editor banner follows the report context even when those channels differ. A paused submission service leaves browser controls enabled. Reference delivery recovery clears its own notice without suppressing a settings failure.

## Manual attachment states (2026-11-02)

The private-region editor component uses normal token-backed text and controls in every theme, with accessible labels on the source path, rectangle spin buttons and time input. A 100% source-scale scrollable preview uses nearest-neighbour texture sampling and an explicit contains-no-private-data action. Dated account-required/unknown/unavailable states, missing or changed files, uncertain time, unsupported HDR/colour, invalid geometry and storage failures have text plus an action; none relies on colour. Passive results never change focus, view or window state. Current Report ID/version/binding and account identity filter stale results. Manual Report composes the controls with accepted account state even offline. Passive updates preserve unfinished input and do not clear another Report's pending request. Native visual acceptance remains pending.

Editing the file or source coordinates hides the old preview. A pending replacement remains visible after a failed request. The user can discard it. While trimming, the editor hides the file controls and the numeric review omits the parent image. The user can move between editing, review and cancellation without modifying the saved draft. An explicit confirmation saves the smaller region and clears the previous source selection. A failed copy check clears the earlier readiness message and requires a separate repair decision.

## Manual numeric review states (2026-11-02)

Manual Report composes price/status review with Reporting-owned counters and required-decision targets. Major/minor/no-reference states use existing theme tokens, text and semantic icons; stale Minor displays as Equal while retaining its unlowered comparison. Value approval opens only after an explicit action and requires a second explicit action in the dialog. F8/Shift+F8 records durable focus without approval, with stable widget identities across counter changes. Passive reference checks keep previous details visible with an updating notice, suspend approval and preserve keyboard focus; unfinished input delays admission. Failed checks wait for an explicit retry. Numeric review and attachment readiness remain separate from complete release readiness. Native visual/accessibility acceptance remains pending.

## Existing widget rendition checkpoint (2026-11-03)

Chips, deviation badges, fields and raised panels use small radii; minor badges have an outline. Toast tones are a closed `SemanticTone` enum with actual foreground/background/border tokens. Built-in button focus uses the 2 px focus ring; text-selection backgrounds remain separate from row selection. Exact manual-review values use grouped Mono text, positive delta signs, U+2212 and adjacent percent signs without changing domain decisions. Native walkthroughs, full state matrices and independent text-edit focus styling remain open. See [component adoption](components.md).

## Shared credential feedback

Corrected 2026-12-12. `AccountState` distinguishes unconfigured, rejected and validated identities. No validated secret key, invalid key and not allowed use `key-off`, `lock-x` and `ban` respectively with critical foreground text. A validated key uses `lock-check` and success foreground. Invalid input/token, update-required, connection and secure-store failures retain their typed messages and separate edit/key/update/cloud/store symbols. Connection, update and store failures use caution foreground and never imply a banned account. Disabled, banned and RSI-verification distinctions from the archive cannot be inferred from this model.

Secret key and own-token entry start masked, use explicit Show/Hide actions and reset visibility on replacement, validation or clearing. The key confusion hint stays immediately below its field. Complete fields and actions are vertically composed within the existing page scroll area; clipped controls and the Settings account expander reveal only on gained focus. A persistent credential input scope preserves keyboard focus when passive feedback inserts text without following the changed layout. Drawn contracts cover masking and actual painted output, accessible names, command lifetime/clearing/busy/fallback behaviour and minimum-size keyboard reachability at ordinary/double zoom across three themes. These checks do not establish native rendering, screen-reader or operating-system scaling acceptance.
