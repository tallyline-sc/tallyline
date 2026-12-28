# Accessibility report

> **Doc type:** Living reference — acceptance protocol, current checks and historical measurements. Last reviewed: 2026-12-28.

**Status on 2026-12-12.** Both R-UI-17 and R-UI-17a are mandatory under [ADR-0016](../adr/0016-language-and-accessibility.md). No Windows or Linux release result or manual tester availability is recorded here. [ADR-0005](../adr/0005-rust-and-egui.md) replaced JavaFX with egui. Keep historical token calculations and headless checks separate from installed application and screen-reader evidence.

## Four-mode palette checks

On 28 December 2026 the [contrast tests](../../crates/ui/tests/design_system/contrast.rs) passed on Windows for four Sky palettes. The 196 dark and 196 light pairs and the same 201 high-contrast pairs in each brightness give 794 declared evaluations. Each high-contrast palette includes 100 text pairs at 7:1. The [source checks](../../crates/ui/tests/design_system/palette.rs) compared all 99 colour roles in each mode with the Rust channels and alpha. The [offline example tests](../../crates/ui/examples/design_system/tests.rs) checked the four choices, automatic contrast selectors and 396 colour values in generated markup.

This evidence covers token calculations and generated markup. Rendered contrast, native Light high contrast, the shared profiles and screen-reader acceptance remain open under [ADR-0019](../adr/0019-shared-egui.md). The historical report below covers a different set of checks.

## Current desktop checks

- **Stored OCR drafts.** [Headless tests](../../crates/ui/tests/shell_layout/captures/ocr.rs) check the named region, keyboard activation, list and commodity navigation at 200% in high contrast, English and German values, distinct empty and error states, and refusal of stale responses. The [masked page tests](../../crates/ui/tests/shell_layout/captures/ocr_panels.rs) inspect separate image names, keyboard zoom and pan, page changes, retry, leaving Home and the focus rectangle at 200%. The [source selection test](../../crates/ui/tests/shell_layout/captures/ocr_selection.rs) checks the focused price action before and after the saved decision and a late comparison. It also checks that a missing preview blocks both choices and a failed stock change retains keyboard focus. [Manual corrections](../../crates/ui/tests/shell_layout/captures/ocr_corrections.rs) cover input focus, explicit clearing of zero stock, Escape after a failed save and a language change during decimal input. Undo stays within one edit. Enter moves to the save action without saving. If the time limit passes, the user can cancel and return to the saved value. [The focus and recognition outlines](../../crates/ui/tests/shell_layout/captures/ocr_field_checks.rs) remain separate. These tests use the internal AccessKit tree. Native screen-reader behaviour remains unverified.
- **Saved OCR decisions.** [Price prompts](../../crates/ui/tests/shell_layout/captures/ocr_price_prompt.rs) return focus to the price when the age limit closes the dialog. The [stock prompt for 0 SCU](../../crates/ui/tests/shell_layout/captures/ocr_stock_prompt.rs) starts on Cancel, returns to its own trigger on Escape and reveals the quantity after approval, even with a major price deviation on the same row. The German test checks manual input without a linked page and the polite save failure announcement. Moving to another field while the image loads takes precedence. Expiry and invalid input disable saving without announcing a pending operation. Failed approvals and [version warnings](../../crates/ui/tests/shell_layout/captures/ocr_versions.rs) use polite live regions in the internal tree.
- **Saved inventory status.** The [headless keyboard tests](../../crates/ui/tests/shell_layout/captures/ocr_status.rs) check visible F8 focus on a status-only row, the reference and major deviation in the accessible description, initial focus on Cancel and a polite German announcement when the save conflicts. They also check the empty selection, side-specific choices, visible focus on the same commodity’s status button after saving and clearing after a catalogue change.
- **Saved OCR findings.** The [working amounts](../../crates/ui/tests/shell_layout/captures/ocr_findings.rs) carry the selected commodity’s saved trade-side warning in their accessible description. With no local name, [F8 navigation](../../crates/ui/tests/shell_layout/captures/ocr_deviations.rs) still identifies the commodity by UEX ID. The [size field](../../crates/ui/tests/shell_layout/captures/ocr_cards.rs) identifies a local terminal limit violation before and after the image is loaded. These checks cover the internal accessibility tree.

- **Screenshot folder preview.** [Channel tests](../../crates/ui/tests/shell_layout/folder_preview/channel.rs) exercise the named radio group, keyboard focus, checked state and polite target announcement, including high contrast at 200%. [Cutoff tests](../../crates/ui/tests/shell_layout/folder_preview/cutoff.rs) cover an English-to-German switch during editing, a shared warning for older files and an announced validation error linked to the field. [Session tests](../../crates/ui/tests/shell_layout/folder_preview/management.rs) exercise keyboard toggling, explicit read-only path inspection, concealment on navigation and focus after removal. [Access checks](../../crates/ui/tests/shell_layout/folder_preview/access.rs) cover numbered live results, keyboard cancellation, repeated outcomes and focus in the path field. [Channel editing](../../crates/ui/tests/shell_layout/folder_preview/edit.rs) covers disclosure state, arrow keys, focus through a language change and target announcements. [Interaction tests](../../crates/ui/tests/shell_layout/folder_preview/guard.rs) check disabled controls, stable focus during access checks and the second folder’s identity while editing the first. [Filter tests](../../crates/ui/tests/shell_layout/folder_preview/filters.rs) check keyboard editing at 200% in high contrast, English and German labels, error descriptions, the age warning, Escape with two editors, focus return and disabled actions during a settings save. [Interaction tests for filters](../../crates/ui/tests/shell_layout/folder_preview/interaction.rs) exercise Tab and Shift+Tab, the visible input frame at 200%, a draft shared between onboarding and Settings, exact fractions of a second and German error and cancel controls. These tests inspect the internal AccessKit tree.
- **Manual import.** [Drawn tests](../../crates/ui/tests/shell_layout/folder_preview/import.rs) check single-folder and global activation, disabled sources, cancellation, keyboard focus in high contrast at 200%, polite status and cancellation during worker shutdown. A pointer release over the changing Cancel action cannot request a second scan. Native assistive technology checks remain open.
- **Files set aside.** [Keyboard and AccessKit tests](../../crates/ui/tests/shell_layout/folder_preview/retry.rs) cover English and German at 200%, the labelled original path, loading and failure messages, page changes, single-file retry, cancellation and focus return. Native screen reader checks remain open.

- **Import history.** [Queue tests](../../crates/ui/tests/shell_layout/captures/history.rs) distinguish the startup and last scan groups even when both contain the same reason and count. The startup summary uses a polite live region and keeps its identity across a language change.
- **Game channel navigation.** [AccessKit tests](../../crates/ui/tests/shell_layout/captures/navigation.rs) cover keyboard navigation across 64 images at 200% in High contrast, wrapping to the first pending image, polite position and count announcements, the association between action and count, switching to German and preserving focus after a delayed confirmation. Tab and Shift+Tab traverse the controls in both directions. The displayed count follows regional conventions across a live language switch with 1,234 images. Native screen reader checks remain open.

- The [manual size tests](../../crates/ui/tests/manual_reports/batches/cargo.rs) check the omission reason, source and age in the internal AccessKit tree. The [layout test](../../crates/ui/tests/shell_layout/cargo.rs) scrolls to the reason and the full seven-size list at 800 × 640 and 200% in English and German across Light, Dark and High contrast. It checks each text box against its clip and the viewport and rejects elided text. Native screen reader checks remain open.

- **Interrupted database write.** The [startup notice test](../../crates/ui/tests/shell_layout/storage_startup.rs) checks that the English and German instructions fit at 200% in high contrast. The internal AccessKit tree exposes the instructions as a polite live region. A late settings event cannot re-enable imports or sending.
- **Masked OCR files.** The [English headless test](../../crates/ui/tests/shell_layout/panel_usage.rs) checks the named region at 800 × 640 and 200% in high contrast. Space starts the check. Pressing Enter while the button is busy does not start a second check. The button retains visible focus when the three totals appear. The internal AccessKit tree marks the summary as a polite live region. No export or connection command is issued. A second test checks that unavailable storage is distinct from zero and that switching to German reformats the displayed byte count without requesting a new scan. Native Linux behaviour and screen reader output remain untested.

- **Connection test.** The [headless diagnostics tests](../../crates/ui/tests/shell_layout/connection_test.rs) exercise a separate public request in both languages. The action retains keyboard focus during the wait and its result appears in a polite live region. A local preview and its confirmation remain separate. Native speech and proxy behaviour require installed tests.

- **Private screenshot preview.** The [headless preview tests](../../crates/ui/tests/manual_attachments/preview.rs) find one labelled image across multiple textures and use Space to confirm the same selection in English and German. They check the pixel values, scroll to the final corner, compare the bounds of adjacent tiles and verify that an incomplete display offers no confirmation. The [numeric review test](../../crates/ui/tests/manual_review/integration.rs) checks that the dialogue shows the image only after privacy confirmation, including after a change in texture limit. These checks cover egui paint commands and its internal accessibility tree.

- **Manual terminal inspection.** The [editor tests](../../crates/ui/tests/manual_attachments/corners.rs) check linked input errors, discard during delivery, stale replies, closing, display refusal and stable keyboard zoom in both languages. The [shell tests](../../crates/ui/tests/shell_layout/terminal_panels.rs) traverse the file and all 17 coordinates with Tab at 800 × 640, zoom and pan the shop independently and check visible controls. These are automated tree and layout checks. Native screen-reader and user acceptance remain open.
- **Corrected queue fields.** The [field navigation test](../../crates/ui/tests/shell_layout/captures/recovery.rs) tabs through the commodity, price and quantity. The [paint checks](../../crates/ui/tests/shell_layout/captures/recovery/shop_paint.rs) inspect the skewed outline, texture coordinates, physical pixels and keyboard zoom at 2× and 1.25× using a larger test viewport. [Competing areas](../../crates/ui/tests/shell_layout/captures/shop/sources.rs) require an explicit choice. The [German check](../../crates/ui/tests/shell_layout/captures/shop.rs) covers a field with no image source at 200% zoom. This evidence covers synthetic inputs in the egui harness. Native speech and physical display changes remain open.
- **Combined readings.** [Keyboard and accessibility tree tests](../../crates/ui/tests/shell_layout/captures/shop/group.rs) use high contrast at 200% zoom. They check image and card labels, both prices, German prices after a language change, focus during the local check and after hiding the preview and removal of stale results after a choice changes. Native screen reader output remains unverified.
- **Working values.** [Comparison tests](../../crates/ui/tests/shell_layout/captures/shop/worksheet.rs) check the painted source on focus, keyboard selection, independent edits and cancellation, localised decimals and the error association on an invalid price. They use the internal AccessKit tree.
- **Reference details.** [Field descriptions](../../crates/ui/tests/shell_layout/captures/shop/deviations.rs) distinguish a UEX observation, the user's accepted report and a commodity average. A focused selection exposes the same comparison as its working field with a polite live region. The tests cover the doubled price band, zero stock, changed settings and unavailable comparisons. The [edit checks](../../crates/ui/tests/shell_layout/captures/shop/worksheet.rs) cover cancellation, invalid input and a language switch in the internal tree.
- **Queue deviation navigation.** The [keyboard and pointer tests](../../crates/ui/tests/shell_layout/captures/shop/deviation_navigation.rs) exercise a polite summary, F8 and Shift+F8, repeated button clicks and switching to German at 200% in High contrast. They check a masked crop after a jump, an off-screen field, an open Help menu and simultaneous paste and navigation. Native announcements and mixed-display rendering still need manual verification.
- **Terminal choice.** The [keyboard tests](../../crates/ui/tests/shell_layout/captures/shop/terminal_choices.rs) use high contrast at 200% zoom. They cover an unselected single match, equal names with distinct UEX IDs across pages, clearing a choice and ignoring a late comparison after a reference refresh. The tests inspect egui focus and labels. Native screen reader output remains unverified.
- [Two-image comparison](../../crates/ui/tests/shell_layout/captures/shop/comparison.rs) checks the source texture on keyboard activation, the selected image through an English to German change, missing evidence, duplicate commodities and invalidation on recheck. It follows the retained row’s original number through a language change and checks the cargo strip on both images when one reading is uncertain. The high-contrast harness exercises 800 × 640 at 200% zoom. This checks rendered textures and the internal accessibility tree. Native assistive technology remains untested.
- [Scrolled shop comparison](../../crates/ui/tests/shell_layout/captures/shop/section_continuation.rs) checks high-contrast field focus at 200% zoom, switching between both source textures, removal of an inherited detail and the English and German gap labels. A reversed pair retains its original image numbers. This is internal AccessKit evidence. The live hint distinguishes an unknown trade side from an unreadable scrollbar. The same tests check a partial name without field controls and prevent unrecognised text from reaching labels. [Choice tests](../../crates/ui/tests/shell_layout/captures/shop/comparison.rs) check duplicate warnings, exclusions and reopened choices.
- [Commodity choices](../../crates/ui/tests/shell_layout/captures/shop/names.rs) exercise Tab, Enter and Space, same-name UEX IDs, focus after paging, reversible exclusion and English to German changes. The test checks that the original detail is painted after a choice. These checks cover the internal tree and rendering only.
- **Manual crop controls.** The [crop tests](../../crates/ui/tests/manual_attachments/crop.rs) check keyboard focus, four labelled spin buttons, cancellation, release blocking and exact sampling across four tiles at 100% and 200%. The [request tests](../../crates/ui/tests/manual_attachments/requests.rs) cover failure recovery and changing drafts. The [preview tests](../../crates/ui/tests/manual_attachments/preview.rs) use the pan actions to reach the final pixel. These checks do not establish native screen reader support.

- **Local diagnostics.** The [Help menu tests](../../crates/ui/tests/shell_layout/diagnostics.rs) open the page with the keyboard in both bundled languages at 800 × 640. Focus reaches the preview action. Tab moves into the read-only documents identified by filename. Tab then reaches the folder, the public-attachment acknowledgement and the save action. At 200% zoom the tests exercise all three themes, single delivery and the result after an account update. The public-attachment warning and failure message are separate from the document contents. No native screen-reader result is claimed.

Corrected 2026-12-12. The Tallyline floors are 4.5:1 for text, 7:1 for High contrast text and 3:1 for state indicators, focus rings and other meaningful non-text marks. Preserve higher declared ratios wherever they apply. Thresholds use the full ratio before rounding. See the [interaction review](review.md) for the application of these criteria to desktop software.

Run `cargo test --locked -p tallyline-ui --test design_system`. The [Rust checks](../../crates/ui/tests/design_system.rs) use [resolved egui colours](../../crates/egui/src/tokens.rs) and the [declared matrix](../../ui/design-tokens/pairings.json). They compare the DTCG source against 99 colours in each theme and evaluate sRGB relative luminance, with the specified backdrop for translucent scrims.

| Palette checks on 2026-12-28 | Dark | Light | Dark high contrast | Light high contrast | Total |
|---|---:|---:|---:|---:|---:|
| Tested | 196 | 196 | 201 | 201 | 794 |
| Below floor | 0 | 0 | 0 | 0 | 0 |

The 18 additional pairs cover the hover mark on the hovered row, minor, major and missing-reference outlines on their fills, selected text and focus on a pressed accent. [Derived checks](../../crates/ui/tests/design_system/contrast.rs) also exercise intersecting states, focus, semantic tones, body text and links. These overlap the declared matrix and are counted separately.

| Mark against its background | Theme | Before | Current | Action |
|---|---|---:|---:|---|
| Hover bar on hovered row | Dark | 2.54 | 3.94 | Use `border-strong` |
| Hover bar on hovered row | Light | 2.31 | 3.83 | Use `border-strong` |
| Minor deviation outline on its fill | Light | 2.95 | 5.79 | Use `deviation-minor-fg` |
| Same outline on selection | Light | 2.73 | 5.35 | Retain the outline while selected |
| Same outline on hover | Light | 2.93 | 5.74 | Retain the outline while hovering |

Ratios in this table are rounded to the nearest hundredth. High contrast retains its existing hover bar at 10.78:1. No colours are sampled from a screenshot in these calculations.

### Outline icon checks

Corrected 2026-12-12. [ADR-0017](../adr/0017-tabler-outline-icons.md) changes the desktop to 197 Tabler outlines and Tallyline’s `gamepad-off`. The earlier Material Symbols atlas checks and geometric measurements below remain historical. They provide no pass result for the new renderer.

The [catalogue checks](../../crates/egui/tests/symbols.rs) exercise every mark at 16, 20 and 24 logical px in all three themes at 80, 100, 125, 150, 175 and 200%. They check vector positions, foreground, line width and dot radii. The 2026-12-12 Windows headless egui/WGPU inspection rendered the reference-data view and sheets of all 198 symbols at 100% in Light, 125% in Dark and 150% in High contrast. The small link modifiers and HDR letters benefit from their visible labels. These sheets do not cover every background or a physical monitor.

Compare 16, 20 and 24 logical px at the same 1.5 logical px stroke. Check that the question marks in `eye-question` and `database-question` retain their dots, the warning in `alert-octagon` remains distinct and the diagonal in `gamepad-off` survives scaling. Compare all three themes on plain, hovered, selected and marked backgrounds. Verify 3:1 for meaningful marks, 24 × 24 minimum targets, a visible focus ring and a label that conveys the task without the symbol. Record the native display scale separately from the app setting. See the [rendered checks](tokens.md#rendered-checks).

### Evidence boundary

- **Manual reassessment, 2026-12-13.** The [editor tests](../../crates/ui/tests/manual_review/notices.rs) check both bundled languages. A change to a required decision adds a polite label for its commodity and field. Initial decisions stay silent. A repeated snapshot keeps the same node, and simultaneous stock and status decisions use distinct nodes. F8 navigates without approving. Tests also cover typing in a search field while the worker is busy, editing a focused price after an update, and late results after a second refresh. These checks cover the internal tree. The timing and wording spoken by native screen readers remain unverified.

- **Inventory fields, 2026-12-13.** The [field descriptions](../../crates/ui/tests/manual_review/inventory_descriptions.rs) cover stock of 100 SCU against zero, status 5 against 3 and the pending decisions for both. The tests check suppression during an edit and restoration on Escape. [Status errors](../../crates/ui/tests/manual_reports/batches/status.rs) distinguish a missing list for the current side from a code outside the list. A refused side change restores the prior explanation and retains the typed code. Both languages link the input to the current error as a polite message. These are internal tree checks.

- **Staff guidance, 2026-12-13.** [Shell tests](../../crates/ui/tests/shell_layout/staff.rs) use distinct LIVE and PTU messages to check the global summary, new capture and resumed Draft. They cover a changed report key, blank and overlong messages, and literal text without a click action. At 800 × 640 and 200% in German, all three palettes keep the summary on one painted line and the focused price input inside its clip as the banner changes. A separate typing test retains the terminal query and focus through a multiline update. These checks cover egui paint and the internal AccessKit tree. Native speech remains untested.

- **Native gallery controls, 2026-12-13.** The [headless gallery tests](../../crates/ui/tests/widget_gallery.rs) exercise 72 combinations at 800 × 640 with two languages, three palettes, two spacing presets and six text sizes. They compare the selected surface colour and spacing with the active style. F8 reaches the price decision. Enter opens the dialogue on Cancel. Enter and Escape return to the original action. [Paint checks](../../crates/ui/tests/resources/paint.rs) compare button and accessibility bounds in physical pixels, verify clipping, measure button text against its fill and check the active stroke against the panel colour. The checks use egui shapes and the internal accessibility tree. In separate keyboard tests a saved approval focuses the next open decision unless the user has moved focus. At 200% a queue preview exposes a polite status update and returns focus to Reset example. Native display scaling, final framebuffer pixels, screen readers and the full workflow matrix remain open.

- **Language checkpoint, 2026-12-13.** The [two bundled Fluent packs](../../crates/ui/languages/) each have a manifest and 22 area files. Both sets of message IDs match the [typed catalogue](../../crates/ui/src/catalogue/message.rs). The [catalogue tests](../../crates/ui/src/catalogue/tests.rs) cover source comments, protected labels, missing messages and plural forms. Check [editable decimals](../../crates/ui/src/number_text.rs), [UTC dates](../../crates/ui/src/attachment_views.rs), [background notices](../../crates/ui/src/background_failure.rs) and the queue’s independent row and attempt plurals in both languages during native acceptance.
- **Submission feedback.** The [release tests](../../crates/ui/tests/submission_controls.rs) check that each blocked row carries its local number, commodity ID and reason in either language, even with an empty row between errors. A different Report, revision or mapped target must not inherit the decision. An account change hides the previous account’s policy and observation history. The unchanged observation age belongs to the Report.
- **Field and row actions.** The release tests distinguish a missing price, stock or status from a pending confirmation in polite messages in both languages. The [takeover tests](../../crates/ui/tests/manual_reports/batches/takeover.rs) target each commodity by its button name, reverse the row order and check that Enter applies only the chosen reference.
- **Uncertain delivery.** The [shell tests](../../crates/ui/tests/shell_layout/notices.rs) check one persistent polite label per newly uncertain job, including two overlapping outcomes. They exercise skipped intermediate states, stale snapshots and resolution without taking focus from terminal search. Existing history is visible in the queue without a fresh announcement at startup. Verify actual speech and timing with the native screen readers.
- **Rejections.** The [rejection tests](../../crates/ui/tests/shell_layout/rejections.rs) check separate polite notices with a submission number and recovery action. Keyboard and AccessKit dismissal leave the queue entry and other notices intact. The first snapshot is silent, including when it contains two revisions of one job.
- **Capture time.** The [attachment tests](../../crates/ui/tests/manual_attachments/preview.rs) use AccessKit input in both languages. Malformed seconds, overflow and times later than the observation expose a linked error. Correcting a value clears that relationship. Only explicit confirmation issues a command.
- **Row withdrawal.** [Drawn queue tests](../../crates/ui/tests/submission_queue/withdrawal.rs) check English and German status text, a stable polite live region, disabled actions and explicit recovery. At 800 × 640 and 200% zoom the tests check the pending and withdrawn labels, contrast and status symbols in all three themes. [Keyboard tests](../../crates/ui/tests/submission_queue/lifecycle.rs) check visible focus before and after a passive insertion at 100% and 200%. Scrolling away by hand leaves the queue in place. These assertions inspect the internal AccessKit tree. Native announcements still need verification.
- **Size checkpoint, 2026-12-12.** The [configuration tests](../../crates/adapter-files/tests/config/ui_scale.rs) cover saving and reading all six sizes. The [Settings tests](../../crates/ui/tests/shell_layout/settings.rs) check for every label and exercise a change to 200%, a failed save, a reload and keyboard return to 100%. The [storage test](../../crates/app/tests/storage_bootstrap.rs) checks that the choice survives reopening with the coordinated backup. At 800 × 640 the 2× zoom tests exercise a 400 × 320 logical layout. Independent text resizing and physical hit areas still need native checks.
- The 2026-12-12 Windows spot check used the English interface and exposed a clipped queue label. The corrected label has headless sidebar and rail checks. Repeat the walkthrough in both languages at each size, including 80%.
- [Manual acceptance](review.md#acceptance-walkthrough) still includes OS high contrast, 200% text, mixed displays, Linux, reduced motion, rendered pixels and greyscale. Colour-vision simulation and a magnified check of thin features (O-107) are outstanding. ADR-0016 supersedes O-111. Screen-reader verification is mandatory under R-UI-17a. No complete conformance claim follows from these checks.

| Check | Status |
|---|---|
| Colour-vision deficiency simulation and independent cross-check | No result recorded for the current egui rendition |
| Rendered contrast | Native egui pixel measurements outstanding on Windows and Linux |
| Manual keyboard, scaling, motion, contrast, glyph and screen-reader protocol | No completed platform matrix recorded |
| Language and accessibility | The two bundled languages and six combined sizes are available. User pack tools, live reload, independent text scaling, complete AccessKit semantics, the native bridge and workflow checks on both systems remain open. |

## Acceptance protocol

Apply [ADR-0016](../adr/0016-language-and-accessibility.md) to R-UI-17, R-UI-17a and R-L10N-1. Assess WCAG 2.2 level AA using WCAG2ICT for software. Map each applicable EN 301 549 V4.1.1 provision to evidence, including clauses 5 and 11 for the app, 12 for documentation and support, 10 for documents and 9 for web content. Record the reason when a precondition does not apply. This is the project target. Neither the automated checks above nor the historical measurements below establish release conformance.

### Automated editor and settings checks

The [saved size selection check](../../crates/ui/tests/shell_layout/captures/ocr_card_sizes.rs) exercises the keyboard at 800 × 640, High contrast and 200% zoom. It checks the source description and the focused button’s painted bounds after saving and switching to German. The [comparison check](../../crates/ui/tests/shell_layout/captures/ocr_size_reference.rs) verifies that F8 reaches a differing set without reading a file. These are headless checks.

On 12 December 2026 both tests passed on Windows AMD64 using egui 0.38.0. The [language failure test](../../crates/ui/tests/shell_layout/save_failure.rs) uses both bundled languages at 800 × 640. An unsuccessful save leaves the previous language active. The error appears as a persistent live label, its identity survives a repaint and the focused option accepts one explicit Space retry.

The [manual price test](../../crates/ui/tests/shell_layout/price_focus.rs) uses High contrast at 200% in the same window size. Shift+Tab reaches the second row’s price from its SCU field. AccessKit SetValue preserves the German decimal text `9007199254740993,125` with the full frame and value visible. Tab queues the exact value for that row. These tests inspect the internal egui tree. Spoken output, native action delivery and other combinations require separate checks.

The [import version settings tests](../../crates/ui/tests/shell_layout/settings/version_stamp.rs) exercise keyboard editing at 200% in an 800 × 640 window. High contrast covers invalid values, polite feedback, a failed save and a saved zero. Dark mode covers a change to German with pending minutes and keyboard focus intact. Native screen reader output remains unverified.

On 13 December 2026 the Windows AMD64 editor tests also exercised [field-level messages and Escape](../../crates/ui/tests/manual_reports/batches/interactions.rs). The invalid input points to its own polite live label. The German test above checks that correcting a price removes that relationship and leaves the full frame visible at 200%. The [confirmation tests](../../crates/ui/tests/manual_review/price_descriptions.rs) exercise both languages, initial focus on Cancel, Escape, keyboard dismissal, return to the requesting button and a reference change while approval has focus. The field description identifies the reference source and confirmation state for that price. The tests distinguish a fetched price of 100 from an accepted local price of 135, check a second commodity without a reference and suppress stale descriptions while editing. These results cover the internal accessibility tree.

### Known gap in the secondary window

On 12 December 2026 the Windows AMD64 development build (Windows 10.0.26300, egui and eframe 0.38.0, wgpu, executable SHA-256 `71600101840dff7c5c1239aeb600f981970f087663dcddba8d8a50a489a1a773`) showed the English [already-running notice](../../crates/ui/src/activation.rs). An isolated profile held the instance lock without an activation listener. This path starts no account worker. The two-line message and **Close** button were visible. Clicking the button closed the window with exit status zero.

Two Windows UI Automation observations exposed only window chrome. Neither contained the message or the in-app button. This observation covers no screen reader, installed package or Linux session.

On 12 December 2026 the Windows AMD64 development executable with SHA-256 `3ac39080f3c71ea86d82222cd734d4b5bfcf0979c35608121c4300d63db07b1b` used German system preferences and the source font directory. The isolated secondary window displayed the complete three-line notice and the localised **Close** button. Clicking the button closed the window with exit status zero. The [native host test](../../crates/ui/tests/native_activation.rs) separately restored a minimised shell with simulated background events. Native assistive technology was outside these checks.

The [desktop configuration](../../Cargo.toml) omits `eframe/accesskit` for both windows. The egui tests can inspect widget semantics without a native bridge. Integration with Windows UI Automation and Linux AT-SPI remains open under R-UI-17a. Test both windows after integration. The [standalone notice](../../crates/app/src/main.rs) uses a fixed 420 × 140 logical viewport and the system language. Repeat with English and German system preferences, each time selecting the other language in the main window. Check for clipping at enlarged text sizes and verify that users can read the message and invoke **Close** by keyboard and assistive technology.

### Evidence for each candidate

1. **Identify the build.** Record the release, commit, artefact digest, format, architecture, OS and desktop versions, display backend, theme, density, UI language, game language, font and scale settings. Use synthetic Reports, isolated fixtures and dummy credentials. Keep screenshots, logs and transcripts free of personal data.
2. **Check the catalogues.** Verify that every typed message ID exists, is used and has a translator comment in `en-GB`. Parse both complete bundled packs and compare variables, plural behaviour and protected notices. Check **Follow system**, both explicit choices and English fallback. Record the separate user pack cases as open until available. These include regional overrides, long translations, invalid files, missing fonts, reload and removal while editing. Verify keyboard focus and the exact unsaved value survive. Check the visible label, accessible name, errors and announcements after switching. Reject a raw ID or a change to stored values, approval, game anchors or outbound payload.
3. **Inspect the accessibility tree.** For every gallery state and workflow, check the actual name, role, language, value, units, state, actions, relations and reading order. Test keyboard and assistive actions, focus after reflow, dialog containment and return, disabled controls and live updates. Compare state before and after each command. A tree snapshot alone cannot establish what a reader announces.
4. **Inspect the rendered app.** Use the [display matrix](tokens.md#rendered-checks) in both languages and densities across Dark, Light, Dark high contrast and Light high contrast. Measure composited text and indicators, target geometry, clipping, greyscale legibility and the O-107 thin features in the current outlines at 100, 125 and 150%. Verify the 80–200% UI scale, text and display scale independently and together. Measure the final hit areas after app scaling, including at 80%. Adjacent targets must remain separate and each must span at least 24 × 24 logical pixels. Switch contrast and reduced motion while busy.
5. **Operate the installed app.** Complete each applicable workflow below with the keyboard alone. For every release record tester availability by platform and reader. When testers are available, repeat with Narrator and NVDA through Windows UI Automation and with Orca through AT-SPI on Linux, separately on X11 and native Wayland. Record reader and bridge versions, expected and observed speech, missing actions and recovery. Record unavailable combinations as untested with a reason. Keep the screen-reader requirement open for those combinations.
6. **Check help and support.** Verify heading order, meaningful links, image alternatives and instructions that work without colour. Test context help with the app, HTML as web content and any PDF as a document. Verify the [Accessibility](../user/languages-and-accessibility.md#accessibility) and [Adding a language](../user/languages-and-accessibility.md#adding-a-language) chapters, support route and offline availability. Before 1.0, record usability sessions covering critical workflows with users, including assistive technology users. Track findings as issues and record retests.

### Critical workflows

| Task | Observable outcome |
|---|---|
| Start, onboarding and settings | Reach the Fan Kit unit, change language and display preferences, enter masked test credentials and recover from a refused save. Labels, units, errors and focus stay associated. |
| Find reference data and create a manual Report | Search repeated names, distinguish the environment and stale data, enter an exact price and correct a validation error. Read back the unchanged value and unit in each locale. |
| Import and review, when shipped | Import without dragging. Navigate a long table with F8 and Shift+F8. Locate the field, source, confidence and deviation through the structured alternative. Inspect the redacted preview, decline or confirm explicitly and return to the same decision. |
| Release and follow a queue | Use local fixtures only. Distinguish release from sending. Hear offline, blocked, partial, unknown and final outcomes once without losing the edit. Recover without duplicate sends and exercise withdrawal, an uncertain reply and separate queue recovery. |
| Help, errors and recovery | Find support, notices and accessible instructions offline. Check pack validation and safe fallback, dismiss a dialog, and resume the original task. |

### Release statement template

Publish a completed statement with each release. Repeat the evidence row for every relevant combination, including workflows unavailable for manual reader testing. Use **passed**, **failed**, **untested** or **inapplicable** and explain gaps. Unavailable testers do not establish a pass. A missing feature in a release has different scope from a shipped feature that was never tested.

- **Release and scope** — version, date, tag, build and artefact identifiers, included workflows, languages, formats and supported platforms.
- **Assessment** — standards, applicable clauses and criteria, methods, dates and links to automated, visual, keyboard and user evidence. Limit any conformance claim to verified scope.
- **Manual coverage** — available testers by reader and platform, completed workflows and every untested reader, platform and workflow with its reason.
- **Known barriers and support** — user impact, accessible alternatives, open issues, retest plans and an accessible feedback or assistance route. Exclude tester identities and private data.

| Platform, architecture and session | Language and display settings | Reader and version or keyboard only | Workflow and criterion | Result and reason | Evidence, barrier and follow-up |
|---|---|---|---|---|---|
| _Host and build_ | _Pack, theme, scale_ | _Method_ | _Task and step_ | _Outcome_ | _Link or action_ |

## Historical measurements from 2026-10-09

The 794 results below describe the earlier export and its 575 declared pairs. Keep them for comparison only. The Java tools were removed under ADR-0005. The recreated crate has no standalone `tests/contrast.rs`. Use the Rust tests above for current values. The [egui checkpoint](#drawn-egui-foundation-checkpoint-2026-11-03) records the scope of the earlier headless tests.

**Scope of the contrast run.** Every pairing the system declares (575), plus derived checks:
- the focus ring on every surface, deviation background, selection tint and hover tint;
- every confidence border on every deviation background, the selection tint and the hover tint;
- the major-deviation Δ badge;
- the focus ring on the primary and the danger fill;
- the three text colours on every surface and state ground;
- the dark theme's luminance band.

### Contrast (generated)

Generated by `Contrast.java` (removed, see above) from `ui/design-tokens/` (Claude Design system Tallyline 1791542897-a5d3, converted 2026-10-09, run on Temurin 27+35). WCAG 2.2 relative luminance; translucent colours are composited over each ground, and a translucent ground over every surface. A ratio is shown rounded down to two decimals; the pass/fail decision uses the exact value.

| Theme | Checks | Failures | Closest to its floor |
|---|---|---|---|
| dark | 263 | 0 | text-muted on deviation-major-bg: 4.58 (needs 4.50) |
| light | 263 | 0 | success-fg on surface-0: 4.51 (needs 4.50) |
| high-contrast | 268 | 0 | deviation-major-fg on selection-row-bg: 7.41 (needs 7.00) |

**Luminance band (dark theme):** large surfaces at or below 0.04; `text-primary` on `surface-0` = 14.14 (band 7.00–16.00: pass).

| Surface | Relative luminance | Result |
|---|---|---|
| surface-0 | 0.0135 | pass |
| surface-1 | 0.0183 | pass |
| surface-2 | 0.0257 | pass |
| surface-3 | 0.0370 | pass |
| surface-sunken | 0.0091 | pass |

**Failures:** none.

<details><summary>All 794 checks</summary>

| Theme | Check | Foreground | Ground | Ratio | Required |
|---|---|---|---|---|---|
| dark | declared | `text-primary` | `surface-0` | 14.14 | 4.50 |
| dark | declared | `text-primary` | `surface-1` | 13.16 | 4.50 |
| dark | declared | `text-primary` | `surface-2` | 11.86 | 4.50 |
| dark | declared | `text-primary` | `surface-3` | 10.32 | 4.50 |
| dark | declared | `text-primary` | `surface-sunken` | 15.20 | 4.50 |
| dark | declared | `text-primary` | `selection-row-bg` | 10.06 | 4.50 |
| dark | declared | `text-primary` | `row-hover-bg` | 12.20 | 4.50 |
| dark | declared | `text-primary` | `deviation-minor-bg` | 12.60 | 4.50 |
| dark | declared | `text-primary` | `deviation-major-bg` | 9.22 | 4.50 |
| dark | declared | `text-primary` | `no-reference-bg` | 11.87 | 4.50 |
| dark | declared | `text-primary` | `accent-subtle-bg` | 10.11 | 4.50 |
| dark | declared | `text-secondary` | `surface-0` | 9.09 | 4.50 |
| dark | declared | `text-secondary` | `surface-1` | 8.46 | 4.50 |
| dark | declared | `text-secondary` | `surface-2` | 7.62 | 4.50 |
| dark | declared | `text-secondary` | `surface-3` | 6.63 | 4.50 |
| dark | declared | `text-secondary` | `surface-sunken` | 9.77 | 4.50 |
| dark | declared | `text-secondary` | `selection-row-bg` | 6.47 | 4.50 |
| dark | declared | `text-secondary` | `row-hover-bg` | 7.84 | 4.50 |
| dark | declared | `text-secondary` | `deviation-minor-bg` | 8.10 | 4.50 |
| dark | declared | `text-secondary` | `deviation-major-bg` | 5.93 | 4.50 |
| dark | declared | `text-secondary` | `no-reference-bg` | 7.63 | 4.50 |
| dark | declared | `text-secondary` | `accent-subtle-bg` | 6.50 | 4.50 |
| dark | declared | `text-muted` | `surface-0` | 7.03 | 4.50 |
| dark | declared | `text-muted` | `surface-1` | 6.54 | 4.50 |
| dark | declared | `text-muted` | `surface-2` | 5.89 | 4.50 |
| dark | declared | `text-muted` | `surface-3` | 5.13 | 4.50 |
| dark | declared | `text-muted` | `surface-sunken` | 7.55 | 4.50 |
| dark | declared | `text-muted` | `selection-row-bg` | 5.00 | 4.50 |
| dark | declared | `text-muted` | `row-hover-bg` | 6.06 | 4.50 |
| dark | declared | `text-muted` | `deviation-minor-bg` | 6.26 | 4.50 |
| dark | declared | `text-muted` | `deviation-major-bg` | 4.58 | 4.50 |
| dark | declared | `text-muted` | `no-reference-bg` | 5.90 | 4.50 |
| dark | declared | `text-muted` | `accent-subtle-bg` | 5.02 | 4.50 |
| dark | declared | `text-link` | `surface-0` | 9.59 | 4.50 |
| dark | declared | `text-link` | `surface-1` | 8.92 | 4.50 |
| dark | declared | `text-link` | `surface-2` | 8.04 | 4.50 |
| dark | declared | `text-link` | `surface-3` | 6.99 | 4.50 |
| dark | declared | `text-link` | `surface-sunken` | 10.30 | 4.50 |
| dark | declared | `text-on-accent` | `accent` | 9.76 | 4.50 |
| dark | declared | `text-on-accent` | `accent-hover` | 11.42 | 4.50 |
| dark | declared | `text-on-accent` | `accent-pressed` | 8.05 | 4.50 |
| dark | declared | `neutral-fg` | `neutral-bg` | 6.74 | 4.50 |
| dark | declared | `neutral-fg` | `surface-0` | 9.09 | 4.50 |
| dark | declared | `neutral-fg` | `surface-1` | 8.46 | 4.50 |
| dark | declared | `neutral-fg` | `surface-2` | 7.62 | 4.50 |
| dark | declared | `neutral-fg` | `surface-3` | 6.63 | 4.50 |
| dark | declared | `neutral-fg` | `surface-sunken` | 9.77 | 4.50 |
| dark | declared | `neutral-border` | `surface-0` | 4.56 | 3.00 |
| dark | declared | `neutral-border` | `surface-1` | 4.25 | 3.00 |
| dark | declared | `neutral-border` | `surface-2` | 3.83 | 3.00 |
| dark | declared | `neutral-border` | `surface-3` | 3.33 | 3.00 |
| dark | declared | `neutral-border` | `surface-sunken` | 4.90 | 3.00 |
| dark | declared | `info-fg` | `info-bg` | 8.71 | 4.50 |
| dark | declared | `info-fg` | `surface-0` | 10.98 | 4.50 |
| dark | declared | `info-fg` | `surface-1` | 10.21 | 4.50 |
| dark | declared | `info-fg` | `surface-2` | 9.20 | 4.50 |
| dark | declared | `info-fg` | `surface-3` | 8.01 | 4.50 |
| dark | declared | `info-fg` | `surface-sunken` | 11.80 | 4.50 |
| dark | declared | `info-border` | `surface-0` | 4.61 | 3.00 |
| dark | declared | `info-border` | `surface-1` | 4.29 | 3.00 |
| dark | declared | `info-border` | `surface-2` | 3.86 | 3.00 |
| dark | declared | `info-border` | `surface-3` | 3.36 | 3.00 |
| dark | declared | `info-border` | `surface-sunken` | 4.95 | 3.00 |
| dark | declared | `success-fg` | `success-bg` | 7.93 | 4.50 |
| dark | declared | `success-fg` | `surface-0` | 8.60 | 4.50 |
| dark | declared | `success-fg` | `surface-1` | 8.00 | 4.50 |
| dark | declared | `success-fg` | `surface-2` | 7.21 | 4.50 |
| dark | declared | `success-fg` | `surface-3` | 6.27 | 4.50 |
| dark | declared | `success-fg` | `surface-sunken` | 9.24 | 4.50 |
| dark | declared | `success-border` | `surface-0` | 5.46 | 3.00 |
| dark | declared | `success-border` | `surface-1` | 5.08 | 3.00 |
| dark | declared | `success-border` | `surface-2` | 4.58 | 3.00 |
| dark | declared | `success-border` | `surface-3` | 3.98 | 3.00 |
| dark | declared | `success-border` | `surface-sunken` | 5.87 | 3.00 |
| dark | declared | `caution-fg` | `caution-bg` | 8.95 | 4.50 |
| dark | declared | `caution-fg` | `surface-0` | 9.60 | 4.50 |
| dark | declared | `caution-fg` | `surface-1` | 8.93 | 4.50 |
| dark | declared | `caution-fg` | `surface-2` | 8.05 | 4.50 |
| dark | declared | `caution-fg` | `surface-3` | 7.01 | 4.50 |
| dark | declared | `caution-fg` | `surface-sunken` | 10.32 | 4.50 |
| dark | declared | `caution-border` | `surface-0` | 5.92 | 3.00 |
| dark | declared | `caution-border` | `surface-1` | 5.51 | 3.00 |
| dark | declared | `caution-border` | `surface-2` | 4.96 | 3.00 |
| dark | declared | `caution-border` | `surface-3` | 4.32 | 3.00 |
| dark | declared | `caution-border` | `surface-sunken` | 6.36 | 3.00 |
| dark | declared | `critical-fg` | `critical-bg` | 6.59 | 4.50 |
| dark | declared | `critical-fg` | `surface-0` | 6.77 | 4.50 |
| dark | declared | `critical-fg` | `surface-1` | 6.30 | 4.50 |
| dark | declared | `critical-fg` | `surface-2` | 5.68 | 4.50 |
| dark | declared | `critical-fg` | `surface-3` | 4.94 | 4.50 |
| dark | declared | `critical-fg` | `surface-sunken` | 7.28 | 4.50 |
| dark | declared | `critical-border` | `surface-0` | 6.77 | 3.00 |
| dark | declared | `critical-border` | `surface-1` | 6.30 | 3.00 |
| dark | declared | `critical-border` | `surface-2` | 5.68 | 3.00 |
| dark | declared | `critical-border` | `surface-3` | 4.94 | 3.00 |
| dark | declared | `critical-border` | `surface-sunken` | 7.28 | 3.00 |
| dark | declared | `text-on-critical` | `critical-bg-strong` | 5.91 | 4.50 |
| dark | declared | `text-on-success` | `success-bg-strong` | 5.58 | 4.50 |
| dark | declared | `deviation-minor-fg` | `deviation-minor-bg` | 10.00 | 4.50 |
| dark | declared | `deviation-minor-fg` | `surface-sunken` | 12.06 | 4.50 |
| dark | declared | `deviation-minor-fg` | `selection-row-bg` | 7.98 | 4.50 |
| dark | declared | `deviation-minor-fg` | `row-hover-bg` | 9.68 | 4.50 |
| dark | declared | `deviation-major-fg` | `deviation-major-bg` | 4.91 | 4.50 |
| dark | declared | `deviation-major-fg` | `surface-sunken` | 8.08 | 4.50 |
| dark | declared | `deviation-major-fg` | `selection-row-bg` | 5.35 | 4.50 |
| dark | declared | `deviation-major-fg` | `row-hover-bg` | 6.49 | 4.50 |
| dark | declared | `no-reference-fg` | `no-reference-bg` | 8.54 | 4.50 |
| dark | declared | `no-reference-fg` | `surface-sunken` | 10.93 | 4.50 |
| dark | declared | `no-reference-fg` | `selection-row-bg` | 7.23 | 4.50 |
| dark | declared | `no-reference-fg` | `row-hover-bg` | 8.77 | 4.50 |
| dark | declared | `deviation-major-badge-fg` | `deviation-major-badge-bg` | 8.67 | 4.50 |
| dark | declared | `deviation-major-badge-bg` | `surface-sunken` | 8.08 | 3.00 |
| dark | declared | `deviation-major-badge-bg` | `selection-row-bg` | 5.35 | 3.00 |
| dark | declared | `deviation-major-badge-bg` | `row-hover-bg` | 6.49 | 3.00 |
| dark | declared | `reference-outdated-fg` | `surface-sunken` | 10.27 | 4.50 |
| dark | declared | `reference-outdated-fg` | `selection-row-bg` | 6.80 | 4.50 |
| dark | declared | `reference-outdated-fg` | `row-hover-bg` | 8.25 | 4.50 |
| dark | declared | `env-test-fg` | `env-test-bg` | 7.89 | 4.50 |
| dark | declared | `env-test-fg` | `surface-1` | 7.59 | 4.50 |
| dark | declared | `env-test-fg` | `surface-2` | 6.84 | 4.50 |
| dark | declared | `env-production-fg` | `env-production-bg` | 13.16 | 4.50 |
| dark | declared | `border-strong` | `surface-0` | 4.56 | 3.00 |
| dark | declared | `border-strong` | `surface-1` | 4.25 | 3.00 |
| dark | declared | `border-strong` | `surface-2` | 3.83 | 3.00 |
| dark | declared | `border-strong` | `surface-3` | 3.33 | 3.00 |
| dark | declared | `border-strong` | `surface-sunken` | 4.90 | 3.00 |
| dark | declared | `focus-ring` | `surface-0` | 11.79 | 3.00 |
| dark | declared | `focus-ring` | `surface-1` | 10.97 | 3.00 |
| dark | declared | `focus-ring` | `surface-2` | 9.89 | 3.00 |
| dark | declared | `focus-ring` | `surface-3` | 8.60 | 3.00 |
| dark | declared | `focus-ring` | `surface-sunken` | 12.67 | 3.00 |
| dark | declared | `focus-ring` | `selection-row-bg` | 8.39 | 3.00 |
| dark | declared | `focus-ring` | `row-hover-bg` | 10.17 | 3.00 |
| dark | declared | `focus-ring` | `deviation-minor-bg` | 10.51 | 3.00 |
| dark | declared | `focus-ring` | `deviation-major-bg` | 7.69 | 3.00 |
| dark | declared | `focus-ring` | `no-reference-bg` | 9.90 | 3.00 |
| dark | declared | `focus-ring` | `accent-subtle-bg` | 8.43 | 3.00 |
| dark | declared | `focus-ring-on-fill` | `accent` | 9.76 | 3.00 |
| dark | declared | `focus-ring-on-fill` | `accent-hover` | 11.42 | 3.00 |
| dark | declared | `focus-ring-on-fill` | `success-bg-strong` | 5.55 | 3.00 |
| dark | declared | `focus-ring-on-critical` | `critical-bg-strong` | 4.93 | 3.00 |
| dark | declared | `confidence-confirm-border` | `surface-sunken` | 10.32 | 3.00 |
| dark | declared | `confidence-confirm-border` | `selection-row-bg` | 6.83 | 3.00 |
| dark | declared | `confidence-confirm-border` | `row-hover-bg` | 8.28 | 3.00 |
| dark | declared | `confidence-confirm-border` | `deviation-minor-bg` | 8.56 | 3.00 |
| dark | declared | `confidence-confirm-border` | `deviation-major-bg` | 6.26 | 3.00 |
| dark | declared | `confidence-confirm-border` | `no-reference-bg` | 8.06 | 3.00 |
| dark | declared | `confidence-select-border` | `surface-sunken` | 10.32 | 3.00 |
| dark | declared | `confidence-select-border` | `selection-row-bg` | 6.83 | 3.00 |
| dark | declared | `confidence-select-border` | `row-hover-bg` | 8.28 | 3.00 |
| dark | declared | `confidence-select-border` | `deviation-minor-bg` | 8.56 | 3.00 |
| dark | declared | `confidence-select-border` | `deviation-major-bg` | 6.26 | 3.00 |
| dark | declared | `confidence-select-border` | `no-reference-bg` | 8.06 | 3.00 |
| dark | declared | `confidence-correct-border` | `surface-sunken` | 7.28 | 3.00 |
| dark | declared | `confidence-correct-border` | `selection-row-bg` | 4.82 | 3.00 |
| dark | declared | `confidence-correct-border` | `row-hover-bg` | 5.84 | 3.00 |
| dark | declared | `confidence-correct-border` | `deviation-minor-bg` | 6.04 | 3.00 |
| dark | declared | `confidence-correct-border` | `deviation-major-bg` | 4.42 | 3.00 |
| dark | declared | `confidence-correct-border` | `no-reference-bg` | 5.69 | 3.00 |
| dark | declared | `user-entered-border` | `surface-sunken` | 11.73 | 3.00 |
| dark | declared | `user-entered-border` | `selection-row-bg` | 7.76 | 3.00 |
| dark | declared | `user-entered-border` | `row-hover-bg` | 9.41 | 3.00 |
| dark | declared | `user-entered-border` | `deviation-minor-bg` | 9.73 | 3.00 |
| dark | declared | `user-entered-border` | `deviation-major-bg` | 7.12 | 3.00 |
| dark | declared | `user-entered-border` | `no-reference-bg` | 9.16 | 3.00 |
| dark | declared | `confirmed-border` | `surface-sunken` | 9.24 | 3.00 |
| dark | declared | `confirmed-border` | `selection-row-bg` | 6.12 | 3.00 |
| dark | declared | `confirmed-border` | `row-hover-bg` | 7.42 | 3.00 |
| dark | declared | `confirmed-border` | `deviation-minor-bg` | 7.66 | 3.00 |
| dark | declared | `confirmed-border` | `deviation-major-bg` | 5.61 | 3.00 |
| dark | declared | `confirmed-border` | `no-reference-bg` | 7.22 | 3.00 |
| dark | declared | `double-confirmed-border` | `surface-sunken` | 9.24 | 3.00 |
| dark | declared | `double-confirmed-border` | `selection-row-bg` | 6.12 | 3.00 |
| dark | declared | `double-confirmed-border` | `row-hover-bg` | 7.42 | 3.00 |
| dark | declared | `double-confirmed-border` | `deviation-minor-bg` | 7.66 | 3.00 |
| dark | declared | `double-confirmed-border` | `deviation-major-bg` | 5.61 | 3.00 |
| dark | declared | `double-confirmed-border` | `no-reference-bg` | 7.22 | 3.00 |
| dark | declared | `needs-confirmation-fg` | `surface-sunken` | 7.28 | 3.00 |
| dark | declared | `needs-confirmation-fg` | `selection-row-bg` | 4.82 | 3.00 |
| dark | declared | `needs-confirmation-fg` | `row-hover-bg` | 5.84 | 3.00 |
| dark | declared | `selection-row-mark` | `surface-sunken` | 9.22 | 3.00 |
| dark | declared | `selection-row-mark` | `selection-row-bg` | 6.11 | 3.00 |
| dark | declared | `env-test-border` | `surface-1` | 7.59 | 3.00 |
| dark | declared | `env-production-border` | `surface-1` | 4.25 | 3.00 |
| dark | declared | `overlay-stroke-light` | `redaction-fill` | 15.51 | 4.50 |
| dark | declared | `overlay-stroke-light` | `overlay-stroke-dark` | 15.51 | 4.50 |
| dark | declared | `text-primary` | `scrim over (255, 255, 255)` | 9.24 | 4.50 |
| dark | declared | `text-primary` | `scrim over (0, 0, 0)` | 16.90 | 4.50 |
| dark | declared | `text-primary` | `scrim over (230, 90, 30)` | 13.47 | 4.50 |
| dark | declared | `text-primary` | `scrim over (30, 95, 160)` | 14.44 | 4.50 |
| light | declared | `text-primary` | `surface-0` | 13.97 | 4.50 |
| light | declared | `text-primary` | `surface-1` | 15.30 | 4.50 |
| light | declared | `text-primary` | `surface-2` | 15.88 | 4.50 |
| light | declared | `text-primary` | `surface-3` | 16.31 | 4.50 |
| light | declared | `text-primary` | `surface-sunken` | 16.31 | 4.50 |
| light | declared | `text-primary` | `selection-row-bg` | 12.98 | 4.50 |
| light | declared | `text-primary` | `row-hover-bg` | 13.94 | 4.50 |
| light | declared | `text-primary` | `deviation-minor-bg` | 14.05 | 4.50 |
| light | declared | `text-primary` | `deviation-major-bg` | 11.55 | 4.50 |
| light | declared | `text-primary` | `no-reference-bg` | 13.33 | 4.50 |
| light | declared | `text-primary` | `accent-subtle-bg` | 13.40 | 4.50 |
| light | declared | `text-secondary` | `surface-0` | 7.21 | 4.50 |
| light | declared | `text-secondary` | `surface-1` | 7.90 | 4.50 |
| light | declared | `text-secondary` | `surface-2` | 8.20 | 4.50 |
| light | declared | `text-secondary` | `surface-3` | 8.42 | 4.50 |
| light | declared | `text-secondary` | `surface-sunken` | 8.42 | 4.50 |
| light | declared | `text-secondary` | `selection-row-bg` | 6.70 | 4.50 |
| light | declared | `text-secondary` | `row-hover-bg` | 7.19 | 4.50 |
| light | declared | `text-secondary` | `deviation-minor-bg` | 7.25 | 4.50 |
| light | declared | `text-secondary` | `deviation-major-bg` | 5.96 | 4.50 |
| light | declared | `text-secondary` | `no-reference-bg` | 6.88 | 4.50 |
| light | declared | `text-secondary` | `accent-subtle-bg` | 6.92 | 4.50 |
| light | declared | `text-muted` | `surface-0` | 5.80 | 4.50 |
| light | declared | `text-muted` | `surface-1` | 6.35 | 4.50 |
| light | declared | `text-muted` | `surface-2` | 6.59 | 4.50 |
| light | declared | `text-muted` | `surface-3` | 6.77 | 4.50 |
| light | declared | `text-muted` | `surface-sunken` | 6.77 | 4.50 |
| light | declared | `text-muted` | `selection-row-bg` | 5.39 | 4.50 |
| light | declared | `text-muted` | `row-hover-bg` | 5.79 | 4.50 |
| light | declared | `text-muted` | `deviation-minor-bg` | 5.84 | 4.50 |
| light | declared | `text-muted` | `deviation-major-bg` | 4.79 | 4.50 |
| light | declared | `text-muted` | `no-reference-bg` | 5.54 | 4.50 |
| light | declared | `text-muted` | `accent-subtle-bg` | 5.56 | 4.50 |
| light | declared | `text-link` | `surface-0` | 5.81 | 4.50 |
| light | declared | `text-link` | `surface-1` | 6.36 | 4.50 |
| light | declared | `text-link` | `surface-2` | 6.60 | 4.50 |
| light | declared | `text-link` | `surface-3` | 6.78 | 4.50 |
| light | declared | `text-link` | `surface-sunken` | 6.78 | 4.50 |
| light | declared | `text-on-accent` | `accent` | 5.38 | 4.50 |
| light | declared | `text-on-accent` | `accent-hover` | 6.99 | 4.50 |
| light | declared | `text-on-accent` | `accent-pressed` | 8.77 | 4.50 |
| light | declared | `neutral-fg` | `neutral-bg` | 6.88 | 4.50 |
| light | declared | `neutral-fg` | `surface-0` | 7.21 | 4.50 |
| light | declared | `neutral-fg` | `surface-1` | 7.90 | 4.50 |
| light | declared | `neutral-fg` | `surface-2` | 8.20 | 4.50 |
| light | declared | `neutral-fg` | `surface-3` | 8.42 | 4.50 |
| light | declared | `neutral-fg` | `surface-sunken` | 8.42 | 4.50 |
| light | declared | `neutral-border` | `surface-0` | 3.84 | 3.00 |
| light | declared | `neutral-border` | `surface-1` | 4.20 | 3.00 |
| light | declared | `neutral-border` | `surface-2` | 4.36 | 3.00 |
| light | declared | `neutral-border` | `surface-3` | 4.48 | 3.00 |
| light | declared | `neutral-border` | `surface-sunken` | 4.48 | 3.00 |
| light | declared | `info-fg` | `info-bg` | 7.60 | 4.50 |
| light | declared | `info-fg` | `surface-0` | 7.84 | 4.50 |
| light | declared | `info-fg` | `surface-1` | 8.59 | 4.50 |
| light | declared | `info-fg` | `surface-2` | 8.91 | 4.50 |
| light | declared | `info-fg` | `surface-3` | 9.16 | 4.50 |
| light | declared | `info-fg` | `surface-sunken` | 9.16 | 4.50 |
| light | declared | `info-border` | `surface-0` | 3.81 | 3.00 |
| light | declared | `info-border` | `surface-1` | 4.18 | 3.00 |
| light | declared | `info-border` | `surface-2` | 4.33 | 3.00 |
| light | declared | `info-border` | `surface-3` | 4.45 | 3.00 |
| light | declared | `info-border` | `surface-sunken` | 4.45 | 3.00 |
| light | declared | `success-fg` | `success-bg` | 4.55 | 4.50 |
| light | declared | `success-fg` | `surface-0` | 4.51 | 4.50 |
| light | declared | `success-fg` | `surface-1` | 4.94 | 4.50 |
| light | declared | `success-fg` | `surface-2` | 5.13 | 4.50 |
| light | declared | `success-fg` | `surface-3` | 5.27 | 4.50 |
| light | declared | `success-fg` | `surface-sunken` | 5.27 | 4.50 |
| light | declared | `success-border` | `surface-0` | 3.39 | 3.00 |
| light | declared | `success-border` | `surface-1` | 3.71 | 3.00 |
| light | declared | `success-border` | `surface-2` | 3.85 | 3.00 |
| light | declared | `success-border` | `surface-3` | 3.96 | 3.00 |
| light | declared | `success-border` | `surface-sunken` | 3.96 | 3.00 |
| light | declared | `caution-fg` | `caution-bg` | 5.53 | 4.50 |
| light | declared | `caution-fg` | `surface-0` | 5.35 | 4.50 |
| light | declared | `caution-fg` | `surface-1` | 5.86 | 4.50 |
| light | declared | `caution-fg` | `surface-2` | 6.08 | 4.50 |
| light | declared | `caution-fg` | `surface-3` | 6.25 | 4.50 |
| light | declared | `caution-fg` | `surface-sunken` | 6.25 | 4.50 |
| light | declared | `caution-border` | `surface-0` | 3.46 | 3.00 |
| light | declared | `caution-border` | `surface-1` | 3.79 | 3.00 |
| light | declared | `caution-border` | `surface-2` | 3.93 | 3.00 |
| light | declared | `caution-border` | `surface-3` | 4.04 | 3.00 |
| light | declared | `caution-border` | `surface-sunken` | 4.04 | 3.00 |
| light | declared | `critical-fg` | `critical-bg` | 5.34 | 4.50 |
| light | declared | `critical-fg` | `surface-0` | 5.59 | 4.50 |
| light | declared | `critical-fg` | `surface-1` | 6.13 | 4.50 |
| light | declared | `critical-fg` | `surface-2` | 6.36 | 4.50 |
| light | declared | `critical-fg` | `surface-3` | 6.53 | 4.50 |
| light | declared | `critical-fg` | `surface-sunken` | 6.53 | 4.50 |
| light | declared | `critical-border` | `surface-0` | 4.48 | 3.00 |
| light | declared | `critical-border` | `surface-1` | 4.90 | 3.00 |
| light | declared | `critical-border` | `surface-2` | 5.09 | 3.00 |
| light | declared | `critical-border` | `surface-3` | 5.23 | 3.00 |
| light | declared | `critical-border` | `surface-sunken` | 5.23 | 3.00 |
| light | declared | `text-on-critical` | `critical-bg-strong` | 6.53 | 4.50 |
| light | declared | `text-on-success` | `success-bg-strong` | 5.27 | 4.50 |
| light | declared | `deviation-minor-fg` | `deviation-minor-bg` | 5.79 | 4.50 |
| light | declared | `deviation-minor-fg` | `surface-sunken` | 6.71 | 4.50 |
| light | declared | `deviation-minor-fg` | `selection-row-bg` | 5.34 | 4.50 |
| light | declared | `deviation-minor-fg` | `row-hover-bg` | 5.74 | 4.50 |
| light | declared | `deviation-major-fg` | `deviation-major-bg` | 4.82 | 4.50 |
| light | declared | `deviation-major-fg` | `surface-sunken` | 6.80 | 4.50 |
| light | declared | `deviation-major-fg` | `selection-row-bg` | 5.41 | 4.50 |
| light | declared | `deviation-major-fg` | `row-hover-bg` | 5.81 | 4.50 |
| light | declared | `no-reference-fg` | `no-reference-bg` | 6.88 | 4.50 |
| light | declared | `no-reference-fg` | `surface-sunken` | 8.42 | 4.50 |
| light | declared | `no-reference-fg` | `selection-row-bg` | 6.70 | 4.50 |
| light | declared | `no-reference-fg` | `row-hover-bg` | 7.19 | 4.50 |
| light | declared | `deviation-major-badge-fg` | `deviation-major-badge-bg` | 5.05 | 4.50 |
| light | declared | `deviation-major-badge-bg` | `surface-sunken` | 5.05 | 3.00 |
| light | declared | `deviation-major-badge-bg` | `selection-row-bg` | 4.02 | 3.00 |
| light | declared | `deviation-major-badge-bg` | `row-hover-bg` | 4.31 | 3.00 |
| light | declared | `reference-outdated-fg` | `surface-sunken` | 6.77 | 4.50 |
| light | declared | `reference-outdated-fg` | `selection-row-bg` | 5.39 | 4.50 |
| light | declared | `reference-outdated-fg` | `row-hover-bg` | 5.79 | 4.50 |
| light | declared | `env-test-fg` | `env-test-bg` | 5.99 | 4.50 |
| light | declared | `env-test-fg` | `surface-1` | 6.82 | 4.50 |
| light | declared | `env-test-fg` | `surface-2` | 7.07 | 4.50 |
| light | declared | `env-production-fg` | `env-production-bg` | 15.30 | 4.50 |
| light | declared | `border-strong` | `surface-0` | 3.84 | 3.00 |
| light | declared | `border-strong` | `surface-1` | 4.20 | 3.00 |
| light | declared | `border-strong` | `surface-2` | 4.36 | 3.00 |
| light | declared | `border-strong` | `surface-3` | 4.48 | 3.00 |
| light | declared | `border-strong` | `surface-sunken` | 4.48 | 3.00 |
| light | declared | `focus-ring` | `surface-0` | 7.34 | 3.00 |
| light | declared | `focus-ring` | `surface-1` | 8.04 | 3.00 |
| light | declared | `focus-ring` | `surface-2` | 8.34 | 3.00 |
| light | declared | `focus-ring` | `surface-3` | 8.57 | 3.00 |
| light | declared | `focus-ring` | `surface-sunken` | 8.57 | 3.00 |
| light | declared | `focus-ring` | `selection-row-bg` | 6.82 | 3.00 |
| light | declared | `focus-ring` | `row-hover-bg` | 7.32 | 3.00 |
| light | declared | `focus-ring` | `deviation-minor-bg` | 7.38 | 3.00 |
| light | declared | `focus-ring` | `deviation-major-bg` | 6.06 | 3.00 |
| light | declared | `focus-ring` | `no-reference-bg` | 7.00 | 3.00 |
| light | declared | `focus-ring` | `accent-subtle-bg` | 7.04 | 3.00 |
| light | declared | `focus-ring-on-fill` | `accent` | 5.38 | 3.00 |
| light | declared | `focus-ring-on-fill` | `accent-hover` | 6.99 | 3.00 |
| light | declared | `focus-ring-on-fill` | `success-bg-strong` | 5.27 | 3.00 |
| light | declared | `focus-ring-on-critical` | `critical-bg-strong` | 6.53 | 3.00 |
| light | declared | `confidence-confirm-border` | `surface-sunken` | 6.25 | 3.00 |
| light | declared | `confidence-confirm-border` | `selection-row-bg` | 4.97 | 3.00 |
| light | declared | `confidence-confirm-border` | `row-hover-bg` | 5.34 | 3.00 |
| light | declared | `confidence-confirm-border` | `deviation-minor-bg` | 5.38 | 3.00 |
| light | declared | `confidence-confirm-border` | `deviation-major-bg` | 4.42 | 3.00 |
| light | declared | `confidence-confirm-border` | `no-reference-bg` | 5.11 | 3.00 |
| light | declared | `confidence-select-border` | `surface-sunken` | 6.25 | 3.00 |
| light | declared | `confidence-select-border` | `selection-row-bg` | 4.97 | 3.00 |
| light | declared | `confidence-select-border` | `row-hover-bg` | 5.34 | 3.00 |
| light | declared | `confidence-select-border` | `deviation-minor-bg` | 5.38 | 3.00 |
| light | declared | `confidence-select-border` | `deviation-major-bg` | 4.42 | 3.00 |
| light | declared | `confidence-select-border` | `no-reference-bg` | 5.11 | 3.00 |
| light | declared | `confidence-correct-border` | `surface-sunken` | 6.53 | 3.00 |
| light | declared | `confidence-correct-border` | `selection-row-bg` | 5.20 | 3.00 |
| light | declared | `confidence-correct-border` | `row-hover-bg` | 5.58 | 3.00 |
| light | declared | `confidence-correct-border` | `deviation-minor-bg` | 5.63 | 3.00 |
| light | declared | `confidence-correct-border` | `deviation-major-bg` | 4.62 | 3.00 |
| light | declared | `confidence-correct-border` | `no-reference-bg` | 5.34 | 3.00 |
| light | declared | `user-entered-border` | `surface-sunken` | 5.57 | 3.00 |
| light | declared | `user-entered-border` | `selection-row-bg` | 4.44 | 3.00 |
| light | declared | `user-entered-border` | `row-hover-bg` | 4.76 | 3.00 |
| light | declared | `user-entered-border` | `deviation-minor-bg` | 4.80 | 3.00 |
| light | declared | `user-entered-border` | `deviation-major-bg` | 3.95 | 3.00 |
| light | declared | `user-entered-border` | `no-reference-bg` | 4.56 | 3.00 |
| light | declared | `confirmed-border` | `surface-sunken` | 5.27 | 3.00 |
| light | declared | `confirmed-border` | `selection-row-bg` | 4.19 | 3.00 |
| light | declared | `confirmed-border` | `row-hover-bg` | 4.50 | 3.00 |
| light | declared | `confirmed-border` | `deviation-minor-bg` | 4.54 | 3.00 |
| light | declared | `confirmed-border` | `deviation-major-bg` | 3.73 | 3.00 |
| light | declared | `confirmed-border` | `no-reference-bg` | 4.31 | 3.00 |
| light | declared | `double-confirmed-border` | `surface-sunken` | 5.27 | 3.00 |
| light | declared | `double-confirmed-border` | `selection-row-bg` | 4.19 | 3.00 |
| light | declared | `double-confirmed-border` | `row-hover-bg` | 4.50 | 3.00 |
| light | declared | `double-confirmed-border` | `deviation-minor-bg` | 4.54 | 3.00 |
| light | declared | `double-confirmed-border` | `deviation-major-bg` | 3.73 | 3.00 |
| light | declared | `double-confirmed-border` | `no-reference-bg` | 4.31 | 3.00 |
| light | declared | `needs-confirmation-fg` | `surface-sunken` | 6.53 | 3.00 |
| light | declared | `needs-confirmation-fg` | `selection-row-bg` | 5.20 | 3.00 |
| light | declared | `needs-confirmation-fg` | `row-hover-bg` | 5.58 | 3.00 |
| light | declared | `selection-row-mark` | `surface-sunken` | 5.38 | 3.00 |
| light | declared | `selection-row-mark` | `selection-row-bg` | 4.29 | 3.00 |
| light | declared | `env-test-border` | `surface-1` | 6.82 | 3.00 |
| light | declared | `env-production-border` | `surface-1` | 4.20 | 3.00 |
| light | declared | `overlay-stroke-light` | `redaction-fill` | 15.51 | 4.50 |
| light | declared | `overlay-stroke-light` | `overlay-stroke-dark` | 15.51 | 4.50 |
| light | declared | `text-primary` | `scrim over (255, 255, 255)` | 15.42 | 4.50 |
| light | declared | `text-primary` | `scrim over (0, 0, 0)` | 12.21 | 4.50 |
| light | declared | `text-primary` | `scrim over (230, 90, 30)` | 13.61 | 4.50 |
| light | declared | `text-primary` | `scrim over (30, 95, 160)` | 13.28 | 4.50 |
| high-contrast | declared | `text-primary` | `surface-0` | 18.80 | 7.00 |
| high-contrast | declared | `text-primary` | `surface-1` | 18.02 | 7.00 |
| high-contrast | declared | `text-primary` | `surface-2` | 17.05 | 7.00 |
| high-contrast | declared | `text-primary` | `surface-3` | 15.94 | 7.00 |
| high-contrast | declared | `text-primary` | `surface-sunken` | 19.66 | 7.00 |
| high-contrast | declared | `text-primary` | `selection-row-bg` | 12.46 | 7.00 |
| high-contrast | declared | `text-primary` | `row-hover-bg` | 14.91 | 7.00 |
| high-contrast | declared | `text-primary` | `deviation-minor-bg` | 17.23 | 7.00 |
| high-contrast | declared | `text-primary` | `deviation-major-bg` | 13.22 | 7.00 |
| high-contrast | declared | `text-primary` | `no-reference-bg` | 14.86 | 7.00 |
| high-contrast | declared | `text-primary` | `accent-subtle-bg` | 13.92 | 7.00 |
| high-contrast | declared | `text-secondary` | `surface-0` | 15.73 | 7.00 |
| high-contrast | declared | `text-secondary` | `surface-1` | 15.07 | 7.00 |
| high-contrast | declared | `text-secondary` | `surface-2` | 14.27 | 7.00 |
| high-contrast | declared | `text-secondary` | `surface-3` | 13.33 | 7.00 |
| high-contrast | declared | `text-secondary` | `surface-sunken` | 16.45 | 7.00 |
| high-contrast | declared | `text-secondary` | `selection-row-bg` | 10.43 | 7.00 |
| high-contrast | declared | `text-secondary` | `row-hover-bg` | 12.47 | 7.00 |
| high-contrast | declared | `text-secondary` | `deviation-minor-bg` | 14.41 | 7.00 |
| high-contrast | declared | `text-secondary` | `deviation-major-bg` | 11.06 | 7.00 |
| high-contrast | declared | `text-secondary` | `no-reference-bg` | 12.43 | 7.00 |
| high-contrast | declared | `text-secondary` | `accent-subtle-bg` | 11.64 | 7.00 |
| high-contrast | declared | `text-muted` | `surface-0` | 13.17 | 7.00 |
| high-contrast | declared | `text-muted` | `surface-1` | 12.63 | 7.00 |
| high-contrast | declared | `text-muted` | `surface-2` | 11.95 | 7.00 |
| high-contrast | declared | `text-muted` | `surface-3` | 11.17 | 7.00 |
| high-contrast | declared | `text-muted` | `surface-sunken` | 13.78 | 7.00 |
| high-contrast | declared | `text-muted` | `selection-row-bg` | 8.74 | 7.00 |
| high-contrast | declared | `text-muted` | `row-hover-bg` | 10.45 | 7.00 |
| high-contrast | declared | `text-muted` | `deviation-minor-bg` | 12.07 | 7.00 |
| high-contrast | declared | `text-muted` | `deviation-major-bg` | 9.26 | 7.00 |
| high-contrast | declared | `text-muted` | `no-reference-bg` | 10.41 | 7.00 |
| high-contrast | declared | `text-muted` | `accent-subtle-bg` | 9.75 | 7.00 |
| high-contrast | declared | `text-link` | `surface-0` | 13.13 | 7.00 |
| high-contrast | declared | `text-link` | `surface-1` | 12.59 | 7.00 |
| high-contrast | declared | `text-link` | `surface-2` | 11.91 | 7.00 |
| high-contrast | declared | `text-link` | `surface-3` | 11.13 | 7.00 |
| high-contrast | declared | `text-link` | `surface-sunken` | 13.74 | 7.00 |
| high-contrast | declared | `text-on-accent` | `accent` | 13.74 | 7.00 |
| high-contrast | declared | `text-on-accent` | `accent-hover` | 16.05 | 7.00 |
| high-contrast | declared | `text-on-accent` | `accent-pressed` | 11.34 | 7.00 |
| high-contrast | declared | `neutral-fg` | `neutral-bg` | 13.62 | 7.00 |
| high-contrast | declared | `neutral-fg` | `surface-0` | 15.73 | 7.00 |
| high-contrast | declared | `neutral-fg` | `surface-1` | 15.07 | 7.00 |
| high-contrast | declared | `neutral-fg` | `surface-2` | 14.27 | 7.00 |
| high-contrast | declared | `neutral-fg` | `surface-3` | 13.33 | 7.00 |
| high-contrast | declared | `neutral-fg` | `surface-sunken` | 16.45 | 7.00 |
| high-contrast | declared | `neutral-border` | `surface-0` | 15.73 | 3.00 |
| high-contrast | declared | `neutral-border` | `surface-1` | 15.07 | 3.00 |
| high-contrast | declared | `neutral-border` | `surface-2` | 14.27 | 3.00 |
| high-contrast | declared | `neutral-border` | `surface-3` | 13.33 | 3.00 |
| high-contrast | declared | `neutral-border` | `surface-sunken` | 16.45 | 3.00 |
| high-contrast | declared | `info-fg` | `info-bg` | 13.04 | 7.00 |
| high-contrast | declared | `info-fg` | `surface-0` | 14.88 | 7.00 |
| high-contrast | declared | `info-fg` | `surface-1` | 14.27 | 7.00 |
| high-contrast | declared | `info-fg` | `surface-2` | 13.50 | 7.00 |
| high-contrast | declared | `info-fg` | `surface-3` | 12.62 | 7.00 |
| high-contrast | declared | `info-fg` | `surface-sunken` | 15.57 | 7.00 |
| high-contrast | declared | `info-border` | `surface-0` | 14.88 | 3.00 |
| high-contrast | declared | `info-border` | `surface-1` | 14.27 | 3.00 |
| high-contrast | declared | `info-border` | `surface-2` | 13.50 | 3.00 |
| high-contrast | declared | `info-border` | `surface-3` | 12.62 | 3.00 |
| high-contrast | declared | `info-border` | `surface-sunken` | 15.57 | 3.00 |
| high-contrast | declared | `success-fg` | `success-bg` | 11.25 | 7.00 |
| high-contrast | declared | `success-fg` | `surface-0` | 13.46 | 7.00 |
| high-contrast | declared | `success-fg` | `surface-1` | 12.90 | 7.00 |
| high-contrast | declared | `success-fg` | `surface-2` | 12.21 | 7.00 |
| high-contrast | declared | `success-fg` | `surface-3` | 11.41 | 7.00 |
| high-contrast | declared | `success-fg` | `surface-sunken` | 14.08 | 7.00 |
| high-contrast | declared | `success-border` | `surface-0` | 13.46 | 3.00 |
| high-contrast | declared | `success-border` | `surface-1` | 12.90 | 3.00 |
| high-contrast | declared | `success-border` | `surface-2` | 12.21 | 3.00 |
| high-contrast | declared | `success-border` | `surface-3` | 11.41 | 3.00 |
| high-contrast | declared | `success-border` | `surface-sunken` | 14.08 | 3.00 |
| high-contrast | declared | `caution-fg` | `caution-bg` | 11.59 | 7.00 |
| high-contrast | declared | `caution-fg` | `surface-0` | 14.46 | 7.00 |
| high-contrast | declared | `caution-fg` | `surface-1` | 13.86 | 7.00 |
| high-contrast | declared | `caution-fg` | `surface-2` | 13.12 | 7.00 |
| high-contrast | declared | `caution-fg` | `surface-3` | 12.26 | 7.00 |
| high-contrast | declared | `caution-fg` | `surface-sunken` | 15.13 | 7.00 |
| high-contrast | declared | `caution-border` | `surface-0` | 14.46 | 3.00 |
| high-contrast | declared | `caution-border` | `surface-1` | 13.86 | 3.00 |
| high-contrast | declared | `caution-border` | `surface-2` | 13.12 | 3.00 |
| high-contrast | declared | `caution-border` | `surface-3` | 12.26 | 3.00 |
| high-contrast | declared | `caution-border` | `surface-sunken` | 15.13 | 3.00 |
| high-contrast | declared | `critical-fg` | `critical-bg` | 8.95 | 7.00 |
| high-contrast | declared | `critical-fg` | `surface-0` | 9.91 | 7.00 |
| high-contrast | declared | `critical-fg` | `surface-1` | 9.50 | 7.00 |
| high-contrast | declared | `critical-fg` | `surface-2` | 8.99 | 7.00 |
| high-contrast | declared | `critical-fg` | `surface-3` | 8.40 | 7.00 |
| high-contrast | declared | `critical-fg` | `surface-sunken` | 10.36 | 7.00 |
| high-contrast | declared | `critical-border` | `surface-0` | 9.91 | 3.00 |
| high-contrast | declared | `critical-border` | `surface-1` | 9.50 | 3.00 |
| high-contrast | declared | `critical-border` | `surface-2` | 8.99 | 3.00 |
| high-contrast | declared | `critical-border` | `surface-3` | 8.40 | 3.00 |
| high-contrast | declared | `critical-border` | `surface-sunken` | 10.36 | 3.00 |
| high-contrast | declared | `text-on-critical` | `critical-bg-strong` | 8.35 | 7.00 |
| high-contrast | declared | `text-on-success` | `success-bg-strong` | 14.08 | 7.00 |
| high-contrast | declared | `deviation-minor-fg` | `deviation-minor-bg` | 15.76 | 7.00 |
| high-contrast | declared | `deviation-minor-fg` | `surface-sunken` | 17.99 | 7.00 |
| high-contrast | declared | `deviation-minor-fg` | `selection-row-bg` | 11.41 | 7.00 |
| high-contrast | declared | `deviation-minor-fg` | `row-hover-bg` | 13.64 | 7.00 |
| high-contrast | declared | `deviation-major-fg` | `deviation-major-bg` | 7.86 | 7.00 |
| high-contrast | declared | `deviation-major-fg` | `surface-sunken` | 11.69 | 7.00 |
| high-contrast | declared | `deviation-major-fg` | `selection-row-bg` | 7.41 | 7.00 |
| high-contrast | declared | `deviation-major-fg` | `row-hover-bg` | 8.86 | 7.00 |
| high-contrast | declared | `no-reference-fg` | `no-reference-bg` | 12.43 | 7.00 |
| high-contrast | declared | `no-reference-fg` | `surface-sunken` | 16.45 | 7.00 |
| high-contrast | declared | `no-reference-fg` | `selection-row-bg` | 10.43 | 7.00 |
| high-contrast | declared | `no-reference-fg` | `row-hover-bg` | 12.47 | 7.00 |
| high-contrast | declared | `deviation-major-badge-fg` | `deviation-major-badge-bg` | 11.69 | 7.00 |
| high-contrast | declared | `deviation-major-badge-bg` | `surface-sunken` | 11.69 | 3.00 |
| high-contrast | declared | `deviation-major-badge-bg` | `selection-row-bg` | 7.41 | 3.00 |
| high-contrast | declared | `deviation-major-badge-bg` | `row-hover-bg` | 8.86 | 3.00 |
| high-contrast | declared | `reference-outdated-fg` | `surface-sunken` | 15.55 | 7.00 |
| high-contrast | declared | `reference-outdated-fg` | `selection-row-bg` | 9.86 | 7.00 |
| high-contrast | declared | `reference-outdated-fg` | `row-hover-bg` | 11.79 | 7.00 |
| high-contrast | declared | `env-test-fg` | `env-test-bg` | 11.53 | 7.00 |
| high-contrast | declared | `env-test-fg` | `surface-1` | 12.85 | 7.00 |
| high-contrast | declared | `env-test-fg` | `surface-2` | 12.16 | 7.00 |
| high-contrast | declared | `env-production-fg` | `env-production-bg` | 18.02 | 7.00 |
| high-contrast | declared | `border-strong` | `surface-0` | 16.79 | 3.00 |
| high-contrast | declared | `border-strong` | `surface-1` | 16.10 | 3.00 |
| high-contrast | declared | `border-strong` | `surface-2` | 15.24 | 3.00 |
| high-contrast | declared | `border-strong` | `surface-3` | 14.24 | 3.00 |
| high-contrast | declared | `border-strong` | `surface-sunken` | 17.57 | 3.00 |
| high-contrast | declared | `focus-ring` | `surface-0` | 20.07 | 3.00 |
| high-contrast | declared | `focus-ring` | `surface-1` | 19.24 | 3.00 |
| high-contrast | declared | `focus-ring` | `surface-2` | 18.21 | 3.00 |
| high-contrast | declared | `focus-ring` | `surface-3` | 17.02 | 3.00 |
| high-contrast | declared | `focus-ring` | `surface-sunken` | 21.00 | 3.00 |
| high-contrast | declared | `focus-ring` | `selection-row-bg` | 13.31 | 3.00 |
| high-contrast | declared | `focus-ring` | `row-hover-bg` | 15.92 | 3.00 |
| high-contrast | declared | `focus-ring` | `deviation-minor-bg` | 18.39 | 3.00 |
| high-contrast | declared | `focus-ring` | `deviation-major-bg` | 14.12 | 3.00 |
| high-contrast | declared | `focus-ring` | `no-reference-bg` | 15.86 | 3.00 |
| high-contrast | declared | `focus-ring` | `accent-subtle-bg` | 14.86 | 3.00 |
| high-contrast | declared | `focus-ring-on-fill` | `accent` | 13.74 | 3.00 |
| high-contrast | declared | `focus-ring-on-fill` | `accent-hover` | 16.05 | 3.00 |
| high-contrast | declared | `focus-ring-on-fill` | `success-bg-strong` | 14.08 | 3.00 |
| high-contrast | declared | `focus-ring-on-critical` | `critical-bg-strong` | 8.91 | 3.00 |
| high-contrast | declared | `confidence-confirm-border` | `surface-sunken` | 15.13 | 3.00 |
| high-contrast | declared | `confidence-confirm-border` | `selection-row-bg` | 9.59 | 3.00 |
| high-contrast | declared | `confidence-confirm-border` | `row-hover-bg` | 11.47 | 3.00 |
| high-contrast | declared | `confidence-confirm-border` | `deviation-minor-bg` | 13.25 | 3.00 |
| high-contrast | declared | `confidence-confirm-border` | `deviation-major-bg` | 10.17 | 3.00 |
| high-contrast | declared | `confidence-confirm-border` | `no-reference-bg` | 11.43 | 3.00 |
| high-contrast | declared | `confidence-select-border` | `surface-sunken` | 15.13 | 3.00 |
| high-contrast | declared | `confidence-select-border` | `selection-row-bg` | 9.59 | 3.00 |
| high-contrast | declared | `confidence-select-border` | `row-hover-bg` | 11.47 | 3.00 |
| high-contrast | declared | `confidence-select-border` | `deviation-minor-bg` | 13.25 | 3.00 |
| high-contrast | declared | `confidence-select-border` | `deviation-major-bg` | 10.17 | 3.00 |
| high-contrast | declared | `confidence-select-border` | `no-reference-bg` | 11.43 | 3.00 |
| high-contrast | declared | `confidence-correct-border` | `surface-sunken` | 10.36 | 3.00 |
| high-contrast | declared | `confidence-correct-border` | `selection-row-bg` | 6.57 | 3.00 |
| high-contrast | declared | `confidence-correct-border` | `row-hover-bg` | 7.86 | 3.00 |
| high-contrast | declared | `confidence-correct-border` | `deviation-minor-bg` | 9.08 | 3.00 |
| high-contrast | declared | `confidence-correct-border` | `deviation-major-bg` | 6.97 | 3.00 |
| high-contrast | declared | `confidence-correct-border` | `no-reference-bg` | 7.83 | 3.00 |
| high-contrast | declared | `user-entered-border` | `surface-sunken` | 16.45 | 3.00 |
| high-contrast | declared | `user-entered-border` | `selection-row-bg` | 10.43 | 3.00 |
| high-contrast | declared | `user-entered-border` | `row-hover-bg` | 12.47 | 3.00 |
| high-contrast | declared | `user-entered-border` | `deviation-minor-bg` | 14.41 | 3.00 |
| high-contrast | declared | `user-entered-border` | `deviation-major-bg` | 11.06 | 3.00 |
| high-contrast | declared | `user-entered-border` | `no-reference-bg` | 12.43 | 3.00 |
| high-contrast | declared | `confirmed-border` | `surface-sunken` | 14.08 | 3.00 |
| high-contrast | declared | `confirmed-border` | `selection-row-bg` | 8.92 | 3.00 |
| high-contrast | declared | `confirmed-border` | `row-hover-bg` | 10.67 | 3.00 |
| high-contrast | declared | `confirmed-border` | `deviation-minor-bg` | 12.33 | 3.00 |
| high-contrast | declared | `confirmed-border` | `deviation-major-bg` | 9.46 | 3.00 |
| high-contrast | declared | `confirmed-border` | `no-reference-bg` | 10.64 | 3.00 |
| high-contrast | declared | `double-confirmed-border` | `surface-sunken` | 14.08 | 3.00 |
| high-contrast | declared | `double-confirmed-border` | `selection-row-bg` | 8.92 | 3.00 |
| high-contrast | declared | `double-confirmed-border` | `row-hover-bg` | 10.67 | 3.00 |
| high-contrast | declared | `double-confirmed-border` | `deviation-minor-bg` | 12.33 | 3.00 |
| high-contrast | declared | `double-confirmed-border` | `deviation-major-bg` | 9.46 | 3.00 |
| high-contrast | declared | `double-confirmed-border` | `no-reference-bg` | 10.64 | 3.00 |
| high-contrast | declared | `needs-confirmation-fg` | `surface-sunken` | 10.36 | 3.00 |
| high-contrast | declared | `needs-confirmation-fg` | `selection-row-bg` | 6.57 | 3.00 |
| high-contrast | declared | `needs-confirmation-fg` | `row-hover-bg` | 7.86 | 3.00 |
| high-contrast | declared | `selection-row-mark` | `surface-sunken` | 13.74 | 3.00 |
| high-contrast | declared | `selection-row-mark` | `selection-row-bg` | 8.71 | 3.00 |
| high-contrast | declared | `env-test-border` | `surface-1` | 12.85 | 3.00 |
| high-contrast | declared | `env-production-border` | `surface-1` | 16.10 | 3.00 |
| high-contrast | declared | `overlay-stroke-light` | `redaction-fill` | 21.00 | 7.00 |
| high-contrast | declared | `overlay-stroke-light` | `overlay-stroke-dark` | 21.00 | 7.00 |
| high-contrast | declared | `text-primary` | `scrim over (255, 255, 255)` | 19.66 | 7.00 |
| high-contrast | declared | `text-primary` | `scrim over (0, 0, 0)` | 19.66 | 7.00 |
| high-contrast | declared | `text-primary` | `scrim over (230, 90, 30)` | 19.66 | 7.00 |
| high-contrast | declared | `text-primary` | `scrim over (30, 95, 160)` | 19.66 | 7.00 |
| high-contrast | declared | `border-default` | `surface-0` | 10.30 | 3.00 |
| high-contrast | declared | `border-default` | `surface-1` | 9.87 | 3.00 |
| high-contrast | declared | `border-default` | `surface-2` | 9.35 | 3.00 |
| high-contrast | declared | `border-default` | `surface-3` | 8.74 | 3.00 |
| high-contrast | declared | `border-default` | `surface-sunken` | 10.78 | 3.00 |
| dark | focus ring | `focus-ring` | `surface-0` | 11.79 | 3.00 |
| dark | focus ring | `focus-ring` | `surface-1` | 10.97 | 3.00 |
| dark | focus ring | `focus-ring` | `surface-2` | 9.89 | 3.00 |
| dark | focus ring | `focus-ring` | `surface-3` | 8.60 | 3.00 |
| dark | focus ring | `focus-ring` | `surface-sunken` | 12.67 | 3.00 |
| dark | focus ring | `focus-ring` | `deviation-minor-bg` | 10.51 | 3.00 |
| dark | focus ring | `focus-ring` | `deviation-major-bg` | 7.69 | 3.00 |
| dark | focus ring | `focus-ring` | `no-reference-bg` | 9.90 | 3.00 |
| dark | focus ring | `focus-ring` | `selection-row-bg` | 8.39 | 3.00 |
| dark | focus ring | `focus-ring` | `row-hover-bg` | 10.17 | 3.00 |
| dark | state on tint | `confidence-confirm-border` | `deviation-minor-bg` | 8.56 | 3.00 |
| dark | state on tint | `confidence-confirm-border` | `deviation-major-bg` | 6.26 | 3.00 |
| dark | state on tint | `confidence-confirm-border` | `no-reference-bg` | 8.06 | 3.00 |
| dark | state on tint | `confidence-confirm-border` | `selection-row-bg` | 6.83 | 3.00 |
| dark | state on tint | `confidence-confirm-border` | `row-hover-bg` | 8.28 | 3.00 |
| dark | state on tint | `confidence-select-border` | `deviation-minor-bg` | 8.56 | 3.00 |
| dark | state on tint | `confidence-select-border` | `deviation-major-bg` | 6.26 | 3.00 |
| dark | state on tint | `confidence-select-border` | `no-reference-bg` | 8.06 | 3.00 |
| dark | state on tint | `confidence-select-border` | `selection-row-bg` | 6.83 | 3.00 |
| dark | state on tint | `confidence-select-border` | `row-hover-bg` | 8.28 | 3.00 |
| dark | state on tint | `confidence-correct-border` | `deviation-minor-bg` | 6.04 | 3.00 |
| dark | state on tint | `confidence-correct-border` | `deviation-major-bg` | 4.42 | 3.00 |
| dark | state on tint | `confidence-correct-border` | `no-reference-bg` | 5.69 | 3.00 |
| dark | state on tint | `confidence-correct-border` | `selection-row-bg` | 4.82 | 3.00 |
| dark | state on tint | `confidence-correct-border` | `row-hover-bg` | 5.84 | 3.00 |
| dark | state on tint | `user-entered-border` | `deviation-minor-bg` | 9.73 | 3.00 |
| dark | state on tint | `user-entered-border` | `deviation-major-bg` | 7.12 | 3.00 |
| dark | state on tint | `user-entered-border` | `no-reference-bg` | 9.16 | 3.00 |
| dark | state on tint | `user-entered-border` | `selection-row-bg` | 7.76 | 3.00 |
| dark | state on tint | `user-entered-border` | `row-hover-bg` | 9.41 | 3.00 |
| dark | state on tint | `confirmed-border` | `deviation-minor-bg` | 7.66 | 3.00 |
| dark | state on tint | `confirmed-border` | `deviation-major-bg` | 5.61 | 3.00 |
| dark | state on tint | `confirmed-border` | `no-reference-bg` | 7.22 | 3.00 |
| dark | state on tint | `confirmed-border` | `selection-row-bg` | 6.12 | 3.00 |
| dark | state on tint | `confirmed-border` | `row-hover-bg` | 7.42 | 3.00 |
| dark | state on tint | `double-confirmed-border` | `deviation-minor-bg` | 7.66 | 3.00 |
| dark | state on tint | `double-confirmed-border` | `deviation-major-bg` | 5.61 | 3.00 |
| dark | state on tint | `double-confirmed-border` | `no-reference-bg` | 7.22 | 3.00 |
| dark | state on tint | `double-confirmed-border` | `selection-row-bg` | 6.12 | 3.00 |
| dark | state on tint | `double-confirmed-border` | `row-hover-bg` | 7.42 | 3.00 |
| dark | delta badge | `deviation-major-badge-fg` | `deviation-major-badge-bg` | 8.67 | 4.50 |
| dark | fill focus | `focus-ring-on-fill` | `accent` | 9.76 | 3.00 |
| dark | fill focus | `focus-ring-on-critical` | `critical-bg-strong` | 4.93 | 3.00 |
| dark | text floor | `text-primary` | `surface-0` | 14.14 | 4.50 |
| dark | text floor | `text-primary` | `surface-1` | 13.16 | 4.50 |
| dark | text floor | `text-primary` | `surface-2` | 11.86 | 4.50 |
| dark | text floor | `text-primary` | `surface-3` | 10.32 | 4.50 |
| dark | text floor | `text-primary` | `surface-sunken` | 15.20 | 4.50 |
| dark | text floor | `text-primary` | `deviation-minor-bg` | 12.60 | 4.50 |
| dark | text floor | `text-primary` | `deviation-major-bg` | 9.22 | 4.50 |
| dark | text floor | `text-primary` | `no-reference-bg` | 11.87 | 4.50 |
| dark | text floor | `text-primary` | `selection-row-bg` | 10.06 | 4.50 |
| dark | text floor | `text-primary` | `row-hover-bg` | 12.20 | 4.50 |
| dark | text floor | `text-secondary` | `surface-0` | 9.09 | 4.50 |
| dark | text floor | `text-secondary` | `surface-1` | 8.46 | 4.50 |
| dark | text floor | `text-secondary` | `surface-2` | 7.62 | 4.50 |
| dark | text floor | `text-secondary` | `surface-3` | 6.63 | 4.50 |
| dark | text floor | `text-secondary` | `surface-sunken` | 9.77 | 4.50 |
| dark | text floor | `text-secondary` | `deviation-minor-bg` | 8.10 | 4.50 |
| dark | text floor | `text-secondary` | `deviation-major-bg` | 5.93 | 4.50 |
| dark | text floor | `text-secondary` | `no-reference-bg` | 7.63 | 4.50 |
| dark | text floor | `text-secondary` | `selection-row-bg` | 6.47 | 4.50 |
| dark | text floor | `text-secondary` | `row-hover-bg` | 7.84 | 4.50 |
| dark | text floor | `text-muted` | `surface-0` | 7.03 | 4.50 |
| dark | text floor | `text-muted` | `surface-1` | 6.54 | 4.50 |
| dark | text floor | `text-muted` | `surface-2` | 5.89 | 4.50 |
| dark | text floor | `text-muted` | `surface-3` | 5.13 | 4.50 |
| dark | text floor | `text-muted` | `surface-sunken` | 7.55 | 4.50 |
| dark | text floor | `text-muted` | `deviation-minor-bg` | 6.26 | 4.50 |
| dark | text floor | `text-muted` | `deviation-major-bg` | 4.58 | 4.50 |
| dark | text floor | `text-muted` | `no-reference-bg` | 5.90 | 4.50 |
| dark | text floor | `text-muted` | `selection-row-bg` | 5.00 | 4.50 |
| dark | text floor | `text-muted` | `row-hover-bg` | 6.06 | 4.50 |
| light | focus ring | `focus-ring` | `surface-0` | 7.34 | 3.00 |
| light | focus ring | `focus-ring` | `surface-1` | 8.04 | 3.00 |
| light | focus ring | `focus-ring` | `surface-2` | 8.34 | 3.00 |
| light | focus ring | `focus-ring` | `surface-3` | 8.57 | 3.00 |
| light | focus ring | `focus-ring` | `surface-sunken` | 8.57 | 3.00 |
| light | focus ring | `focus-ring` | `deviation-minor-bg` | 7.38 | 3.00 |
| light | focus ring | `focus-ring` | `deviation-major-bg` | 6.06 | 3.00 |
| light | focus ring | `focus-ring` | `no-reference-bg` | 7.00 | 3.00 |
| light | focus ring | `focus-ring` | `selection-row-bg` | 6.82 | 3.00 |
| light | focus ring | `focus-ring` | `row-hover-bg` | 7.32 | 3.00 |
| light | state on tint | `confidence-confirm-border` | `deviation-minor-bg` | 5.38 | 3.00 |
| light | state on tint | `confidence-confirm-border` | `deviation-major-bg` | 4.42 | 3.00 |
| light | state on tint | `confidence-confirm-border` | `no-reference-bg` | 5.11 | 3.00 |
| light | state on tint | `confidence-confirm-border` | `selection-row-bg` | 4.97 | 3.00 |
| light | state on tint | `confidence-confirm-border` | `row-hover-bg` | 5.34 | 3.00 |
| light | state on tint | `confidence-select-border` | `deviation-minor-bg` | 5.38 | 3.00 |
| light | state on tint | `confidence-select-border` | `deviation-major-bg` | 4.42 | 3.00 |
| light | state on tint | `confidence-select-border` | `no-reference-bg` | 5.11 | 3.00 |
| light | state on tint | `confidence-select-border` | `selection-row-bg` | 4.97 | 3.00 |
| light | state on tint | `confidence-select-border` | `row-hover-bg` | 5.34 | 3.00 |
| light | state on tint | `confidence-correct-border` | `deviation-minor-bg` | 5.63 | 3.00 |
| light | state on tint | `confidence-correct-border` | `deviation-major-bg` | 4.62 | 3.00 |
| light | state on tint | `confidence-correct-border` | `no-reference-bg` | 5.34 | 3.00 |
| light | state on tint | `confidence-correct-border` | `selection-row-bg` | 5.20 | 3.00 |
| light | state on tint | `confidence-correct-border` | `row-hover-bg` | 5.58 | 3.00 |
| light | state on tint | `user-entered-border` | `deviation-minor-bg` | 4.80 | 3.00 |
| light | state on tint | `user-entered-border` | `deviation-major-bg` | 3.95 | 3.00 |
| light | state on tint | `user-entered-border` | `no-reference-bg` | 4.56 | 3.00 |
| light | state on tint | `user-entered-border` | `selection-row-bg` | 4.44 | 3.00 |
| light | state on tint | `user-entered-border` | `row-hover-bg` | 4.76 | 3.00 |
| light | state on tint | `confirmed-border` | `deviation-minor-bg` | 4.54 | 3.00 |
| light | state on tint | `confirmed-border` | `deviation-major-bg` | 3.73 | 3.00 |
| light | state on tint | `confirmed-border` | `no-reference-bg` | 4.31 | 3.00 |
| light | state on tint | `confirmed-border` | `selection-row-bg` | 4.19 | 3.00 |
| light | state on tint | `confirmed-border` | `row-hover-bg` | 4.50 | 3.00 |
| light | state on tint | `double-confirmed-border` | `deviation-minor-bg` | 4.54 | 3.00 |
| light | state on tint | `double-confirmed-border` | `deviation-major-bg` | 3.73 | 3.00 |
| light | state on tint | `double-confirmed-border` | `no-reference-bg` | 4.31 | 3.00 |
| light | state on tint | `double-confirmed-border` | `selection-row-bg` | 4.19 | 3.00 |
| light | state on tint | `double-confirmed-border` | `row-hover-bg` | 4.50 | 3.00 |
| light | delta badge | `deviation-major-badge-fg` | `deviation-major-badge-bg` | 5.05 | 4.50 |
| light | fill focus | `focus-ring-on-fill` | `accent` | 5.38 | 3.00 |
| light | fill focus | `focus-ring-on-critical` | `critical-bg-strong` | 6.53 | 3.00 |
| light | text floor | `text-primary` | `surface-0` | 13.97 | 4.50 |
| light | text floor | `text-primary` | `surface-1` | 15.30 | 4.50 |
| light | text floor | `text-primary` | `surface-2` | 15.88 | 4.50 |
| light | text floor | `text-primary` | `surface-3` | 16.31 | 4.50 |
| light | text floor | `text-primary` | `surface-sunken` | 16.31 | 4.50 |
| light | text floor | `text-primary` | `deviation-minor-bg` | 14.05 | 4.50 |
| light | text floor | `text-primary` | `deviation-major-bg` | 11.55 | 4.50 |
| light | text floor | `text-primary` | `no-reference-bg` | 13.33 | 4.50 |
| light | text floor | `text-primary` | `selection-row-bg` | 12.98 | 4.50 |
| light | text floor | `text-primary` | `row-hover-bg` | 13.94 | 4.50 |
| light | text floor | `text-secondary` | `surface-0` | 7.21 | 4.50 |
| light | text floor | `text-secondary` | `surface-1` | 7.90 | 4.50 |
| light | text floor | `text-secondary` | `surface-2` | 8.20 | 4.50 |
| light | text floor | `text-secondary` | `surface-3` | 8.42 | 4.50 |
| light | text floor | `text-secondary` | `surface-sunken` | 8.42 | 4.50 |
| light | text floor | `text-secondary` | `deviation-minor-bg` | 7.25 | 4.50 |
| light | text floor | `text-secondary` | `deviation-major-bg` | 5.96 | 4.50 |
| light | text floor | `text-secondary` | `no-reference-bg` | 6.88 | 4.50 |
| light | text floor | `text-secondary` | `selection-row-bg` | 6.70 | 4.50 |
| light | text floor | `text-secondary` | `row-hover-bg` | 7.19 | 4.50 |
| light | text floor | `text-muted` | `surface-0` | 5.80 | 4.50 |
| light | text floor | `text-muted` | `surface-1` | 6.35 | 4.50 |
| light | text floor | `text-muted` | `surface-2` | 6.59 | 4.50 |
| light | text floor | `text-muted` | `surface-3` | 6.77 | 4.50 |
| light | text floor | `text-muted` | `surface-sunken` | 6.77 | 4.50 |
| light | text floor | `text-muted` | `deviation-minor-bg` | 5.84 | 4.50 |
| light | text floor | `text-muted` | `deviation-major-bg` | 4.79 | 4.50 |
| light | text floor | `text-muted` | `no-reference-bg` | 5.54 | 4.50 |
| light | text floor | `text-muted` | `selection-row-bg` | 5.39 | 4.50 |
| light | text floor | `text-muted` | `row-hover-bg` | 5.79 | 4.50 |
| high-contrast | focus ring | `focus-ring` | `surface-0` | 20.07 | 3.00 |
| high-contrast | focus ring | `focus-ring` | `surface-1` | 19.24 | 3.00 |
| high-contrast | focus ring | `focus-ring` | `surface-2` | 18.21 | 3.00 |
| high-contrast | focus ring | `focus-ring` | `surface-3` | 17.02 | 3.00 |
| high-contrast | focus ring | `focus-ring` | `surface-sunken` | 21.00 | 3.00 |
| high-contrast | focus ring | `focus-ring` | `deviation-minor-bg` | 18.39 | 3.00 |
| high-contrast | focus ring | `focus-ring` | `deviation-major-bg` | 14.12 | 3.00 |
| high-contrast | focus ring | `focus-ring` | `no-reference-bg` | 15.86 | 3.00 |
| high-contrast | focus ring | `focus-ring` | `selection-row-bg` | 13.31 | 3.00 |
| high-contrast | focus ring | `focus-ring` | `row-hover-bg` | 15.92 | 3.00 |
| high-contrast | state on tint | `confidence-confirm-border` | `deviation-minor-bg` | 13.25 | 3.00 |
| high-contrast | state on tint | `confidence-confirm-border` | `deviation-major-bg` | 10.17 | 3.00 |
| high-contrast | state on tint | `confidence-confirm-border` | `no-reference-bg` | 11.43 | 3.00 |
| high-contrast | state on tint | `confidence-confirm-border` | `selection-row-bg` | 9.59 | 3.00 |
| high-contrast | state on tint | `confidence-confirm-border` | `row-hover-bg` | 11.47 | 3.00 |
| high-contrast | state on tint | `confidence-select-border` | `deviation-minor-bg` | 13.25 | 3.00 |
| high-contrast | state on tint | `confidence-select-border` | `deviation-major-bg` | 10.17 | 3.00 |
| high-contrast | state on tint | `confidence-select-border` | `no-reference-bg` | 11.43 | 3.00 |
| high-contrast | state on tint | `confidence-select-border` | `selection-row-bg` | 9.59 | 3.00 |
| high-contrast | state on tint | `confidence-select-border` | `row-hover-bg` | 11.47 | 3.00 |
| high-contrast | state on tint | `confidence-correct-border` | `deviation-minor-bg` | 9.08 | 3.00 |
| high-contrast | state on tint | `confidence-correct-border` | `deviation-major-bg` | 6.97 | 3.00 |
| high-contrast | state on tint | `confidence-correct-border` | `no-reference-bg` | 7.83 | 3.00 |
| high-contrast | state on tint | `confidence-correct-border` | `selection-row-bg` | 6.57 | 3.00 |
| high-contrast | state on tint | `confidence-correct-border` | `row-hover-bg` | 7.86 | 3.00 |
| high-contrast | state on tint | `user-entered-border` | `deviation-minor-bg` | 14.41 | 3.00 |
| high-contrast | state on tint | `user-entered-border` | `deviation-major-bg` | 11.06 | 3.00 |
| high-contrast | state on tint | `user-entered-border` | `no-reference-bg` | 12.43 | 3.00 |
| high-contrast | state on tint | `user-entered-border` | `selection-row-bg` | 10.43 | 3.00 |
| high-contrast | state on tint | `user-entered-border` | `row-hover-bg` | 12.47 | 3.00 |
| high-contrast | state on tint | `confirmed-border` | `deviation-minor-bg` | 12.33 | 3.00 |
| high-contrast | state on tint | `confirmed-border` | `deviation-major-bg` | 9.46 | 3.00 |
| high-contrast | state on tint | `confirmed-border` | `no-reference-bg` | 10.64 | 3.00 |
| high-contrast | state on tint | `confirmed-border` | `selection-row-bg` | 8.92 | 3.00 |
| high-contrast | state on tint | `confirmed-border` | `row-hover-bg` | 10.67 | 3.00 |
| high-contrast | state on tint | `double-confirmed-border` | `deviation-minor-bg` | 12.33 | 3.00 |
| high-contrast | state on tint | `double-confirmed-border` | `deviation-major-bg` | 9.46 | 3.00 |
| high-contrast | state on tint | `double-confirmed-border` | `no-reference-bg` | 10.64 | 3.00 |
| high-contrast | state on tint | `double-confirmed-border` | `selection-row-bg` | 8.92 | 3.00 |
| high-contrast | state on tint | `double-confirmed-border` | `row-hover-bg` | 10.67 | 3.00 |
| high-contrast | delta badge | `deviation-major-badge-fg` | `deviation-major-badge-bg` | 11.69 | 7.00 |
| high-contrast | fill focus | `focus-ring-on-fill` | `accent` | 13.74 | 3.00 |
| high-contrast | fill focus | `focus-ring-on-critical` | `critical-bg-strong` | 8.91 | 3.00 |
| high-contrast | text floor | `text-primary` | `surface-0` | 18.80 | 7.00 |
| high-contrast | text floor | `text-primary` | `surface-1` | 18.02 | 7.00 |
| high-contrast | text floor | `text-primary` | `surface-2` | 17.05 | 7.00 |
| high-contrast | text floor | `text-primary` | `surface-3` | 15.94 | 7.00 |
| high-contrast | text floor | `text-primary` | `surface-sunken` | 19.66 | 7.00 |
| high-contrast | text floor | `text-primary` | `deviation-minor-bg` | 17.23 | 7.00 |
| high-contrast | text floor | `text-primary` | `deviation-major-bg` | 13.22 | 7.00 |
| high-contrast | text floor | `text-primary` | `no-reference-bg` | 14.86 | 7.00 |
| high-contrast | text floor | `text-primary` | `selection-row-bg` | 12.46 | 7.00 |
| high-contrast | text floor | `text-primary` | `row-hover-bg` | 14.91 | 7.00 |
| high-contrast | text floor | `text-secondary` | `surface-0` | 15.73 | 7.00 |
| high-contrast | text floor | `text-secondary` | `surface-1` | 15.07 | 7.00 |
| high-contrast | text floor | `text-secondary` | `surface-2` | 14.27 | 7.00 |
| high-contrast | text floor | `text-secondary` | `surface-3` | 13.33 | 7.00 |
| high-contrast | text floor | `text-secondary` | `surface-sunken` | 16.45 | 7.00 |
| high-contrast | text floor | `text-secondary` | `deviation-minor-bg` | 14.41 | 7.00 |
| high-contrast | text floor | `text-secondary` | `deviation-major-bg` | 11.06 | 7.00 |
| high-contrast | text floor | `text-secondary` | `no-reference-bg` | 12.43 | 7.00 |
| high-contrast | text floor | `text-secondary` | `selection-row-bg` | 10.43 | 7.00 |
| high-contrast | text floor | `text-secondary` | `row-hover-bg` | 12.47 | 7.00 |
| high-contrast | text floor | `text-muted` | `surface-0` | 13.17 | 7.00 |
| high-contrast | text floor | `text-muted` | `surface-1` | 12.63 | 7.00 |
| high-contrast | text floor | `text-muted` | `surface-2` | 11.95 | 7.00 |
| high-contrast | text floor | `text-muted` | `surface-3` | 11.17 | 7.00 |
| high-contrast | text floor | `text-muted` | `surface-sunken` | 13.78 | 7.00 |
| high-contrast | text floor | `text-muted` | `deviation-minor-bg` | 12.07 | 7.00 |
| high-contrast | text floor | `text-muted` | `deviation-major-bg` | 9.26 | 7.00 |
| high-contrast | text floor | `text-muted` | `no-reference-bg` | 10.41 | 7.00 |
| high-contrast | text floor | `text-muted` | `selection-row-bg` | 8.74 | 7.00 |
| high-contrast | text floor | `text-muted` | `row-hover-bg` | 10.45 | 7.00 |

</details>

### Icon feature width

Run 2026-10-09 (SP-5) on the 156 glyphs of the "Icons used" table of version `1791542897-a5d3`, from `@material-symbols/svg-400@0.47.6` (npm tarball, sha512 integrity as published by the registry; SHA-256 `0a74f3a0f4562a34190a89902fa99dba41f3796c0b79e500065b8dcb2553c01f`), style `rounded`, `-fill`. The tarball sits in a scratch directory and is not vendored; vendoring is stage 3.

**Method.** Each path is filled with the non-zero rule and rasterised without anti-aliasing at 240 × 240 px (4 units of the 960-unit grid per pixel). The local thickness of a pixel is the diameter of the largest inscribed disc that contains it (exact Euclidean distance transform); it is measured on the ink and on the gaps, with the area outside the icon counted as gap, and scaled to a 16 px icon. Per glyph the 5th percentile is reported, so that single pixels at pointed tips do not decide.

**Result: the brief's minimum of about 1.5 px at 16 px is not met.** The strokes of wght 400 at opsz 48 are about 60 units wide, 1.0 px at 16 px and 1.25 px at 20 px.

| At 16 px, 5th percentile | below 1.5 px | below 1.2 px | below 1.0 px |
|---|---|---|---|
| Ink (strokes) | 105 of 156 | 100 | 74 |
| Gaps (counters, cut-outs) | 51 of 156 | 40 | 17 |

Thinnest ink: `hdr_off` and `hdr_on` 0.73 px, `rule_settings` 0.79 px, `fiber_new` and `history_toggle_off` 0.87 px. Narrowest gaps: `point_of_sale` 0.47 px, `fiber_new` 0.73 px, `block` and `help` 0.88 px, `help_center` 0.95 px. Filled glyphs such as `info`, `error` and `schedule` keep their ink but have gaps of about 1 px. **Comparison with wght 600** (`@material-symbols/svg-600@0.47.6`, fetched the same way with the owner's approval; SHA-256 `76a5dec392c84dabe396030ecce703c9ae110aa6da678ec46d9f45fe90fc5bbb`; same method). Its strokes are about 1.3 px at 16 px. The heavier weight thickens the strokes but narrows the gaps, so no combination meets the floor for every glyph:

| Glyphs below 1.5 px (5th percentile) | Ink at 16 px | Gaps at 16 px | Ink at 20 px | Gaps at 20 px |
|---|---|---|---|---|
| wght 400 | 105 | 51 | 100 | 40 |
| wght 600 | 104 | 57 | 59 | 39 |

**Decision (O-107, @greluc, 2026-10-09):** the icons stay at wght 400. Instead of the fixed 1.5 px floor, the manual protocol checks the anti-aliased JavaFX rendering at 100, 125 and 150 %, and a glyph that is not legible there is replaced through Claude Design; the first candidates are `point_of_sale`, `hdr_on`, `hdr_off`, `fiber_new` and `rule_settings`. Not yet checked: how JavaFX's anti-aliased `SVGPath` renders these widths at 100 %, 125 % and 150 % (stage 4, manual protocol).

**Note 2026-10-12:** under ADR-0005 the icons are glyphs of a font rendered by egui, not JavaFX `SVGPath`, so the rendering check at 100, 125 and 150 % is repeated on the egui rendition; the measured geometric widths above stand. The delivered crate's icon font is modified and subset (open condition of O-112).

## Drawn egui foundation checkpoint (2026-11-03)

Corrected 2026-11-03: the recreated crate had no `tests/contrast.rs` despite the earlier note. Drawn contracts observe token colours, custom widget geometry, keyboard button focus, muted text, selection and dialog surfaces across three themes and two densities. Actual installed/shaped faces are checked against the DTCG ramp. A public confirmation-dialog contract observes its scrim; exact-decimal review contracts inspect Mono text. These are egui paint contracts, not measured pixel contrast or native/manual acceptance. Historical token contrast results stand; the native scale/text-size protocol and independent TextEdit focus remain open. See [component adoption](components.md).

## Restored font contract coverage — 2026-11-03

Corrected 2026-11-03: the exact historically approved Material Symbols subset is restored; it is no longer unavailable. Headless egui contracts draw the nine semantic state icons as their named glyphs across Dark, Light and High contrast at 100, 125 and 150 percent, and compare actual atlas areas of all 156 named symbols with the missing-glyph box. A successful glyph lookup alone is not the oracle. This checks resource loading and absence of missing boxes; it does not establish O-107 manual magnified legibility or native/wgpu acceptance. Those checks remain open, including the named thin-feature candidates above.
