# Changelog

All notable changes are recorded here.

## [Unreleased]

- Compare Light high contrast with the three existing modes in both offline design previews. Desktop settings stay unchanged (R-UI-7, R-UI-17).

- Choose the current game version for an uncertain OCR draft when the capture times support it. The choice survives a restart and is checked again after a patch (R-CAP-3b).
- Add reviewed images directly to a matching OCR draft. Compare each differing value, confirm the destination and reopen the same draft with its original and incoming pages (R-OCR-13, I7).
- Merge two saved OCR drafts locally. Choose a draft for each differing field, check the destination and confirm once. Both drafts stay intact if the image check or the transaction fails (R-OCR-13, I7).

- Split a saved OCR draft by capture time. Preview the two boundary pages and save both drafts together. Source selections follow their images and each draft needs its own age check (R-OCR-13).

- Set the maximum age of a game version check for imports in whole minutes. Settings schema 9 defaults to 30 minutes and preserves the OCR storage reserve (R-CAP-3b).

- Choose an inventory status from the local list for the saved trading side. F8 visits status differences, and major differences have their own confirmation. Database schema 27 keeps the status empty on existing OCR drafts (R-VAL-3, R-VAL-7, R-UI-12).

- Choose or omit container sizes from a saved OCR card and use F8 to review differences. Database schema 26 preserves existing drafts without selecting sizes (R-OCR-9, R-UI-10, R-UI-12).

- Confirm major stock differences, including zero SCU, independently of prices in saved OCR drafts. Database schema 25 keeps existing evidence and requires a coordinated backup before upgrade (R-VAL-7, R-UI-12).

- Add a per-user Windows MSI with a Start menu shortcut and a user `PATH` entry (R-NF-2). Its local rollback journal may retain the user `PATH` after uninstall. The plain ZIP is unchanged.

- Add 33 balance-redacted Levski captures from patch 5.0.0 for OCR smoke tests. Recognise a minus sign on expanded shop sections and withhold a section when two labels share a toggle (R-QA-1, R-OCR-4).

- Check the first character against the printed currency sign when reading a shop price. Keep ambiguous digits available for review when the image does not settle the choice. Treat a lone letter O before SCU as a possible zero that requires review (R-OCR-5).
- Recognise shorter and taller shop cards when adjacent outlines agree. Read stock displaced by the Buy label only when the price and quantity are clearly separated (R-OCR-11, R-OCR-5).
- Recognise joined section names and split In Stock or In Demand headings. Keep rows out of the local preview when the two words have no clear toggle (R-OCR-4).

- Check the size of Ship Ammunition before combining shop readings. A misread digit or missing second line can no longer silently select a different size or the unsized item (R-OCR-7, R-OCR-14).

- Check an interrupted SQLite write on a local copy before recovering a supported database. Keep newer databases and marked backups untouched and explain when recovery needs help (R-NF-11).

- Choose a terminal before comparing queued shops, even for a single suggestion. Check which recognised goods are missing from the cached list for that trade side. Rechecking an image clears its choice (R-OCR-8, R-VAL-4).
- Flag a commodity visible only on cut-off cards in two compared shops. Show duplicate and uncertain names before field selection. A partial card supplies no field values (R-OCR-11, R-UI-3).
- Preview two corrected shop images together in the queue. Check each price and stock reading against its image and card. See gaps and differences from the cached assortment. Unidentified cards can be excluded and reopened. The preview leaves reports unchanged (R-OCR-11, R-VAL-4).
- Choose a price from one image and stock from another, or type corrections in the combined preview. Focus a choice to check its highlighted original before deciding. Working values stay in the current comparison (R-OCR-11, R-UI-3).
- Check working prices and stock against the original terminal data. See the source, age and difference beside the field. If only a LIVE commodity average is available, the price comparison uses twice the usual tolerance (R-VAL-2, R-VAL-2a, R-UI-10, R-UI-11).
- See separate counts for minor and major differences in the combined shop preview. Use the previous and next buttons or Shift+F8 and F8 to inspect each working field and its source.
- Compare two scrolled shops in the queue. Follow an open section across adjoining images and see where to capture a gap by image number (R-OCR-11, R-OCR-13, R-UI-3).
- Inspect cargo sizes against their outlines in the masked shop. Compare a field across two images or review unmatched rows separately in the kept image. Keyboard focus follows the selected source at high zoom (R-OCR-9, R-OCR-11, R-UI-3).
- Check wrapped commodity names against both lines of the masked shop. Choose a UEX ID or exclude a row for comparison. Ambiguous names stay undecided until you act. Neither action confirms a Report (R-OCR-7, R-VAL-4, R-UI-3).

- Stop before import or submission when a database contains a backup marker. On a newer database, show the latest matching backup time and explain which later records a restore could lose (R-NF-11).
- Update egui, eframe and the UI test harness to [0.38.1](https://github.com/emilk/egui/releases/tag/0.38.1) for wgpu screenshot fixes and more consistent rendering of monochrome bitmap glyphs (R-SEC-1).

- Preview a screenshot folder with an optional UTC cutoff and try channel choices against the current UEX mapping. Changing the choice reuses the scan and leaves saved settings unchanged (R-CAP-1, R-CAP-3a).
- Add a previewed folder to a temporary list shared by onboarding and Settings. Enable, disable or remove entries without changing files. The list clears on exit (R-CAP-1).
- Edit file types, subfolder inclusion and the UTC cutoff together for a session folder. Cancel changes with Escape. An unchanged cutoff retains its exact time (R-CAP-1, R-CAP-1a).
- Change the game channel of a session folder and review its proposed UEX destination. Images already in the queue keep their assignments (R-CAP-1, R-CAP-3a).
- Check access to any session folder without reading images. Missing folders stay in the list. The queue separates failed and interrupted imports found at startup from the last scan (R-CAP-1c, R-CAP-1d, R-CAP-1e).
- The import worker can retry one failed file and scan all enabled folders. It preserves the first registration for recognised copies and defers expiry after an incomplete scan. Desktop import controls and native file identity checks are still pending (R-CAP-1a, R-CAP-1d).
- Before assigning game versions in the manual import worker, check the last confirmed observation once per batch. Duplicate-only scans make no extra request. Cancelling an import preserves committed images and leaves release checks available (R-CAP-3b).
- SQLite schema 20 retains one original path per image hash and sets aside interrupted decodes on restart. The capture queue restores time, channel decisions and successful LIVE and PTU version observations even when offline. Upgrades require a coordinated backup (R-CAP-1d, R-CAP-3b, R-NF-11).
- Choose 64, 128, 256 or 512 MiB of free space to retain for masked OCR files. Settings schema 8 defaults to 64 MiB and keeps the existing language and zoom. Earlier clients need the paired pre-upgrade backup (R-CAP-7, R-NF-5, R-NF-11). The folder list and queue distinguish low space from unavailable measurements and let you check again.
- Inspect saved OCR values in screen order. Open the corresponding masked page and focus a price or stock quantity for a highlighted shop view and keyboard magnification. Typed values have no linked image detail (R-UI-3).
- Open imported images from Home after restarting. Keyboard focus stays on a usable control when a save removes images from the queue (R-UI-8, R-UI-17).
- Reopen a local OCR draft to see the oldest capture, the time and channel source per page, the saved game version evidence and the original cards. Compare selected prices and stock with local references and move between differences with F8 and Shift+F8. These checks leave the draft unchanged (R-CAP-3b, R-CAP-7, R-UI-3).
- Flag conflicting game versions across saved images and earlier observation times. Show when the latest UEX observation differs. Check the age after acquiring the database write reservation. Return focus to the price if its confirmation dialog expires (partial R-CAP-3b, R-VAL-6).
- Show saved commodity counts and side warnings in the OCR draft. Flag original cargo sizes that exceed the locally known terminal limit without changing any reading (R-UI-12, R-VAL-3, R-VAL-5).
- Show unassessed readings, missing values and typed corrections separately from price and stock deviations. Trace possible amounts to individual image areas, including repeated values. Keep the focus outline visible alongside the recognition warning (partial R-UI-4).
- Show the source and age of container size references on saved OCR drafts. Omitted sizes stay out of deviation counts. Moving away or pressing Escape during image loading cancels a pending price prompt (partial R-UI-10, R-UI-12).
- Save earlier UTC observations, time-limited age confirmations and individual major price decisions in local OCR drafts. Check the masked detail for a selected price. The database upgrade to schema 24 preserves original pages, field choices and confirmations and requires a backup (R-VAL-6, R-VAL-7, R-UI-12, R-NF-11).
- Keep an explicit expiry decision after a clock correction or restart. A failed version refresh preserves the last known version warning (R-VAL-6, R-CAP-3b).
- Choose another price or stock source independently on a saved draft’s masked page. Type a correction or clear one value without changing the original cards. A change to the saved price clears its deviation confirmation (R-OCR-11, R-UI-3, R-VAL-7).
- Confirm the suggested capture time of a queued file or enter an earlier UTC second. Review a warning before keeping an expired time for local use. Check the game version at that instant before grouping. The decision survives restart and keeps the selected game channel and UEX environment (R-CAP-1d, R-CAP-3b, R-CAP-5, R-OCR-13, R-VAL-6).
- Keep unassigned OCR files and report them separately from interrupted writes in Diagnostics. A retry can reuse a complete pair only after comparing its full contents (R-CAP-7).
- SQLite schema 21 adds local OCR Draft storage. The storage layer reopens field choices, alternative readings, review findings and references to separately masked panels. Home lists saved OCR drafts and shows the chosen price and stock with their sources. A separate request opens the masked location and shop panels for one page. Saved values remain visible if the file is missing. Save a local draft explicitly from two compared images. Review the matching report numbers before creating a separate draft. The queue keeps both images until storage confirms the save (R-CAP-7, R-OCR-13, O-152).
- Diagnostics reports local file counts and byte totals for open OCR drafts, unassigned pairs and temporary files on request. Missing files and unmeasured entries are listed separately. The check neither deletes files nor adds details to the support export (R-CAP-7).
- Show time sources, uncertainty and import counts in the capture queue. Confirm a channel choice only once it has been saved (R-CAP-10, R-UI-17a).
- Jump to the next image awaiting a game channel in **Queue and history**. Check whether a confirmed channel came from the folder path, a fixed setting or a choice for that image (R-CAP-3, R-UI-17a).

- Check five known commodity labels from a supplied game language file alongside English names during Draft size review. Keep ambiguous matches unresolved (R-OCR-7).

- Associate located size readings with the original cards and current Draft. Keep contradictory captures for review and withhold sizes that need confirmation (R-OCR-9, R-OCR-11).

- Show available container sizes, their source and their age beside each manual commodity row. Explain why manual submissions omit sizes (R-MAN-2, R-UI-10).

- Count cargo boxes independently of their digits on complete cards with supplied borders. Preserve the size reading for review when the outlines are uncertain (R-OCR-9).

- Check supplied SCU sizes against visible box counts and the selected terminal’s limit. Keep disputed readings for review and compare eligible sets with their own reference age (R-VAL-3, R-UI-10).

- Inspect a terminal when automatic location fails. Enter both outlines and a private header boundary to view two straightened, masked regions locally. Zoom and pan each region independently without changing the report or its evidence (R-UI-6).

- Check the masked location field against locally cached terminals on request. The Windows reader suggests possible matches without selecting a terminal or saving the reading. The manual previews remain available when OCR cannot run (R-OCR-8, R-UI-6).

- Check a ready image in the queue. Find panel outlines locally or enter the corners after an unsuccessful search. Keep the edits if the original file is missing or has changed. Check the corrected location without changing the saved time, channel or UEX destination (R-UI-6).
- Choose **Read shop locally** after correcting a queued image on Windows AMD64. Review possible commodities, prices and quantities. Focus a field to highlight its source and zoom in with the keyboard. Inspect competing readings separately. Uncertain fields stay labelled and the report remains unchanged.
- Keep one masked shop in memory and switch between two compatible images to check a commodity, price or quantity. Tallyline points out conflicting readings and leaves the choice open.
- Trim a manual screenshot in source pixels, including after the original file has been deleted. Inspect the remaining region at 100% or 200% before confirming. Failed replacements keep the old attachment blocked until the selection is resolved (R-MAN-5, R-SUB-7).

- Keep the inventory prompt out of terminal and refinery matches. Distinguish a complete prompt from an unreadable location when evaluating supplied text (R-OCR-21).
- Require confirmation of prices from regions with low contrast or clipped highlights, even if the digit shapes support a repair (R-OCR-18).
- Announce the source of each queue hint and keep keyboard focus on a useful control when the hint list changes.
- Compare supplied card names with the whole commodity catalogue for the selected environment. Keep ambiguous sizes, incomplete names and close alternatives open for selection (R-OCR-7, R-OCR-14).
- Match supplied inventory labels against individual location names and terminal display names. Compare the goods on the captured side and keep uncertain matches open for selection (R-OCR-8).
- Compare supplied readings across complete cards for a single commodity. Retain the alternatives and require selection when timing or confidence cannot establish a later proposal (R-OCR-11).
- Order supplied captures by scrollbar position and identify gaps. Carry open shop sections across reliable joins and keep excluded cargo out of report rows (R-OCR-11).
- Group supplied complete cards by commodity and keep unresolved names separate. Compare fields across eligible sources and flag names seen only on clipped cards (R-OCR-11).
- Compare stitched readings with the selected terminal’s current price list. Keep unobserved and unlisted goods separate, and suppress absence hints for uncertain candidates (R-OCR-11).
- Check supplied OCR prices against digit evidence and the same reference as manual review. Keep real price changes visible and require confirmation when only a reference price supports a correction (R-OCR-6, R-VAL-2b).
- Evaluate layout measurements for each game version and environment. Preserve the preview requirement when the user lifts the version confidence limit for one capture session (R-OCR-19).
- Flag inconsistent sides, unsupported shop sections and unlisted goods in supplied OCR results. Keep the original commodity and distinguish outdated evidence from a current price on the opposite side (R-VAL-3).
- Check explicit missing decisions for supplied scan groups. Reassess coverage, possible observations and the current listing when the evidence changes. Editor and release integration remain open (R-VAL-5).
- Derive a capture time and its certainty from supplied Star Citizen names, file events or clipboard events. Preserve uncertainty across daylight saving transitions. Import and editor wiring remain open (R-CAP-5).
- Resolve a supplied folder channel or fixed setting at import. Wait for version history and require a choice for unknown folders, requested prompts or conflicting UEX targets. File watching and automatic delivery of images to the desktop remain open (R-CAP-3).
- Forward saved game versions to the session queue. Keep older or conflicting observations out of the cache and show a recovery hint. For supplied images, display the capture time, reason for waiting and mapped UEX target on each channel choice (R-CAP-3b, R-UI-13, R-UI-16).
- Check open image files for a stable size and modification time. Retry incomplete writes for up to 30 seconds and reject oversized headers before decoding pixels. The folder watcher, persistent register and queue still need integration (R-CAP-1c, R-CAP-1d).
- Check the content hash before parsing an image and reserve it atomically before decoding. Skip completed imports and known failures across different file names. Wait for a competing decode within the same 30-second budget. These checks use a supplied register (R-CAP-1d).
- Apply a folder's cutoff to the original capture time before reading the image or consulting the register. A later copy keeps its recognised timestamp. An explicit import of older files preserves the submission age limit (R-CAP-1, R-CAP-1a, R-CAP-5).
- Estimate how many screenshot candidates pass a folder's time filter and report the oldest exclusion. The scanner uses names and metadata only, keeps HDR containers visible and reports skipped links or unreadable entries separately (R-CAP-1, R-CAP-8).
- Preview a screenshot folder from setup or Settings. Choose subfolders and file extensions, cancel a scan or include older files in the estimate. The desktop uses modification times and keeps directory names out of results. No folder or image is saved (R-CAP-1).
- Group repeated low contrast and clipped highlights by capture source. The queue can display supplied notices in English and German and hide them per source until exit. Automatic delivery from real screenshots and release calibration remain open (R-OCR-18).
- Show up to five manual drafts with screenshots on Home. Resume a draft by keyboard, check whether its region or time still needs confirmation and keep unfinished input when returning to the editor. Without saved drafts, Home suggests refreshing the reference data until the selected environment has a usable terminal.
- Keep the recorded empty-input acknowledgement test within its two-second deadline. Check the shorter refusal grace period independently with an unresponsive test process.

- Group supplied scans in memory by terminal, side, launcher channel and recording time. Preserve version differences across a patch for review. Import and editor integration remain open (R-OCR-13, R-CAP-3b).

- Classify capture times against separate in-memory LIVE and PTU version histories. Keep patch gaps uncertain and restrict review to adjacent versions. Desktop import and persistence remain open (R-CAP-3b).

- Match terminal layouts by shop and inventory selector geometry across colours. A tie leaves the layout open. A unique estimate still needs a masked preview (R-OCR-3).

- Read shop sections and compare the Buy and Local Market Value tabs on a prepared panel. Keep the trade side undecided when witnesses disagree, and exclude stock messages on cards from header evidence (R-OCR-4).

- Test the UEX connection on demand from Diagnostics. See the HTTP response, masked API status and status counts without sending credentials or saving the result (R-UI-15).

- Name the commodity on each UEX takeover button. Blocked releases identify the field to fill in or confirm. A new UEX rejection shows the next step on every page and can be dismissed independently of its queue entry (R-UI-17, R-UI-17a).

- Check proposed card borders against the rectified shop image. Keep clipped, ambiguous or unsupported cards out of numeric assignment (R-OCR-2, R-OCR-17).

- Give stock and status fields their own reference and confirmation descriptions. If the selected trade side has no status codes, the editor explains how to refresh the list or clear the field (R-MAN-2, R-UI-11, R-UI-17a).

- Announce new price, stock and status decisions in the internal accessibility tree. Keep typing and F8 navigation available across reference changes and discard superseded decision notices (R-UI-12, R-UI-16, R-UI-17a).

- Show UEX staff guidance in the status bar and in Manual Report for the chosen environment. Keep the active search or price field visible when the message changes (R-UI-8, R-UI-16).

- Identify blocked rows and their commodities in both interface languages. Keep review actions bound to the selected Draft and destination. Explain invalid screenshot times at the field and show newly uncertain submissions without taking focus (R-VAL-8, R-UI-16, R-UI-17, R-UI-17a).

- Use both inventory headings to mask the terminal header before filtering preview crops. Conflicting positions block the preview. Full-size privacy confirmation remains mandatory (R-SUB-7).
- Locate the first inventory field alongside the shop. If a frame is missing, keep the measured side and offer separate profile geometry for a mandatory privacy preview (R-OCR-2, R-SUB-7).
- Fit the shop frame from the inventory title and nearby edges. Ambiguous titles and unsupported borders leave the frame unresolved (R-OCR-2, R-OCR-17).
- Check an edited translation template offline with `tallyline --check-language-template <absolute-directory>` (R-L10N-1). The first error identifies the affected file and line when available. The command keeps edits private and leaves the active language untouched.

- Measure regional contrast and stroke saturation against a supplied SDR reference. Synthetic checks cover ordinary white glyphs, suspected PQ, clipping and confidence limits. Release calibration remains open.

- Save the two masked documents shown under **Help → Diagnostics** to a new `tallyline-diagnostics.json` after acknowledging the public-attachment warning. Existing files are preserved.

- Check explicit `self` and `super` imports for module cycles in the architecture gate. Submission results use the shared job identifier directly.

- Export the commented British English translation template, manifest and licence offline with `tallyline --export-language-template <absolute-directory>`. An existing `en-GB` folder stays untouched.

- Inspect wide or tall manual screenshot regions at full size, even when they exceed a single texture. Privacy confirmation stays unavailable if the entire region cannot be displayed.

- Preview local build details and display preferences under **Help → Diagnostics**. The app masks these two sections in memory and discards stale results on account or display changes. Opening the preview sends and saves nothing.

- Keep eligible rows available to copy after reference prices change. Recheck the original values and exclude empty or withdrawn rows from partial corrections (R-SUB-11).

- Allow withdrawal of submitted rows when the editor also contains empty rows. Reject inconsistent withdrawal histories and retain the original submission details for correction (R-SUB-4, R-SUB-10).

- Exclude clipped cards from row extraction and assess supplied price and location ink heights in decoded pixels, even on magnified or tilted panels (R-OCR-11, R-OCR-17).

- Screen a supplied, decoded clipboard image locally. Keep only a fully measured terminal with a matching heading. Automatic monitoring remains off and unconnected (R-OCR-16).
- Recognise outlined cargo sizes as a second terminal clue and distinguish missing English labels from a screen without terminal clues after an unsuccessful fit (R-OCR-16).

- Check the repository’s Git LFS exclusion during builds so a missing or narrowed rule cannot silently enable automatic corpus downloads (O-43).

- Recognise separate terminal price lines across overlapping search windows without retaining their values. The clue alone cannot admit clipboard content (R-OCR-16).

- Connect the local Small reader to terminal label searches. Keep only recognised label geometry and clear the worker’s input tensor after use, including on failure (R-OCR-17).

- Measure inventory lettering in the original OCR crops. A reduced search repeats at decoded resolution when the lettering is small, missing or uncertain (R-OCR-17).

- Report cycles between modules in each workspace library and binary for private module-level `use crate::…` imports.

- Preserve the original submission result and completion time when saving fails. Treat contradictory replies as unknown outcomes requiring review (R-SUB-9, R-SUB-11).

- Check the declared public modules of core libraries, the shared kernel’s exported names and the modules in the application entry point in `cargo xtask architecture`.

- Explore the manual price editor, confirmation dialogue and submission queue in a [native offline gallery](docs/design-system/README.md#native-widgets). Try both languages, all three themes, two spacing presets and all six interface sizes with synthetic data.

- Measure separate black and white points for supplied shop and location panels. Exclude masked filter inputs from both estimates and expose a linear luma stretch for layout analysis. Recognition crops keep their original contrast (R-OCR-18).

- Label the reference used to check a manual price, including your own accepted report. Keep each price field's accessible description in sync with edits, reference updates and explicit confirmation. Keep a focused withdrawal action visible when a newer job arrives (R-UI-17, R-UI-17a).

- Parse OCR price and quantity tokens separately. Retain uncertain currency prefixes and ambiguous digits for review, reject unsupported units and keep neighbouring size labels out of the quantity. Both numeric readers reject contradictory grouping and decimal separators (R-OCR-5).

- Share the price, stock and status deviation rules between manual review and observed candidates. Assessing a candidate leaves the Draft and its approvals unchanged (R-MAN-4, R-VAL-2).

- Reject directories and linked files when reading the game manifest and log. Keep the witness off until explicitly enabled (R-NF-8, R-OCR-20).

- Pick the mapped UEX version when changing a manual Draft's game channel. Preserve the observation time and keep jobs on hold when the published version is blank (R-MAN-6, R-CAP-3, R-CAP-3b, R-SUB-5).

- Keep buy and sell Reports bound to commodities. A matching ID from an item, vehicle purchase or rental cannot confirm a submission, status or withdrawal. The API model recognises all four report types (R-SCOPE-1, R-SCOPE-2).

- Check the private screenshot region before offering a new Draft and again before creating it. A missing or changed region clears the row selection. Restoring it enables a fresh choice without resending the original Report (R-CAP-7, R-SUB-11).

- Restore a single manual input with Escape. Identify the invalid field and commodity in the accessibility tree. Start exact-value confirmation on Cancel and return focus to the requesting control on dismissal (R-MAN-2, R-UI-12, R-UI-16, R-UI-17, R-UI-17a).

- Check the account again after a new refusal, even when two attempts finish in the same second. A blocked receipt lookup leaves account checks available. Neither check resends a Report (R-SUB-9, R-SUB-11).

- A failed language change keeps the saved language and lets you retry by keyboard. The in-app accessibility tree marks the error as a polite update. Native screen-reader support remains open (R-L10N-1, R-UI-17a).

- Update ONNX Runtime to 1.32.0 and Rust to 1.100.1. The schema-two `--build-info` report includes the checked compiler version. Packaging rejects stale reports. Repeat telemetry measurements before the first release (R-NF-12, R-SEC-3, R-SEC-8).

- Choose from six sizes for text and controls, from 80% to 200% with 100% as the default. Settings schema 7 saves the size and language across restarts and uses the coordinated pre-upgrade backup. Explore the updated design system in the offline preview (R-UI-7, R-UI-17, R-NF-5, R-NF-11).

- Start locally with optional account and test setup, follow the suggested Home action and see which submissions need attention. Queue navigation fits the sidebar and UEX row statuses have an explicit prefix (R-UI-1, R-UI-8, R-API-4, R-SUB-8).
- Check the trade side and channel before release, distinguish large changes from missing references and read confirmation details at double zoom. Search results explain empty matches and the icon and label share a single action (R-MAN-1, R-MAN-6, R-UI-2, R-UI-10…12, R-UI-17).

- Update the desktop to egui 0.38 and wgpu 30.0.2. Preserve preview dimensions, text alternatives and the pixel checks for Fan Kit artwork (R-UI-7, R-UI-17a, R-UI-19).

- Update the Linux Secret Service client and exclude its background runtime from credential logging. Keep uncertain writes visible for review (R-NF-4).
- Switch between British English and German or follow the system language, independently of the game. Both bundled Fluent catalogues include plural forms. German uses decimal commas and day-first dates. User-installed packs, live reload and native screen-reader acceptance remain open (R-L10N-1, R-UI-17, R-UI-17a).
- Update the bundled IBM Plex Sans fonts, TLS libraries and SQLite bindings. Retain the bundled SQLite engine and the existing per-client certificate policy (R-API-3, R-UI-7).

- Keep ambiguous production duplicates in row review and prevent automatic duplicate retries across unresolved attempts. Stop retry timers at the attempt limit, on cancellation and on return to Draft. Treat inconsistent success responses, unrecognised server errors and non-HTML 404 failures as uncertain (R-SUB-2, R-SUB-9, R-SUB-11).
- Record the Windows and Linux native targets, clipboard screening before storage and explicit TLS configuration per client. Extend secret scanning to every push and remove the expired OSV exceptions.

- Show saved lifecycle status, editability and check time for verified production rows, with automatic checks and account-throttled manual refresh. Positive decline or expiry atomically revokes only the matching accepted local prior. Failed local saves retry without another HTTP read. (R-SUB-4, R-VAL-7).

- Select individual non-accepted rows after resolving a partial submission. The new Draft requires review. SQLite schema 19 keeps the exact selection across edits and restarts, preserves earlier copies and requires a coordinated backup with settings schema 7 (R-SUB-9, R-SUB-11, R-NF-11).

- Store row withdrawal attempts and confirmed removals in SQLite schema 18. A coordinated backup is required with settings schema 7. Withdraw a verified editable row from the queue and follow its result in English or German. A retry requires an explicit action (R-SUB-4, R-SUB-10, R-NF-11).
- Recheck both cooldown groups, their deadlines and the current session before splitting a queued Report. A changed preview needs a fresh decision (R-SUB-4, R-SUB-8).
- Discard late account validation results after a session change. A key refusal during row withdrawal pauses the queue until a separate read and explicit recovery. Recovery never repeats the removal (R-API-7, R-SUB-11, R-SUB-12).

- Explicitly send the ready rows of a mixed-cooldown Report as a separate released Report while preserving confirmations, observation time, screenshot evidence and optional affinity. Both replacements repeat normal send checks; original history remains intact (R-SUB-4). Database schema 15 requires a coordinated backup.

- Enter optional faction affinity from -100 to 100 in manual capture and the Report editor; an explicit zero stays distinct from an empty field. Commodity submission, queue restart and selected-row copying preserve it, while choosing another terminal clears the terminal-specific value. Database schema 14 requires a coordinated backup; settings remain schema 6 (R-SUB-13, R-NF-11).

- Wait for the exact app token's daily quota reset with visible UTC check times and durable receipt-read holds. Eligible work resumes through all current checks, while original attempts and restart review remain intact; schema 13 requires coordinated backup and settings remain schema 6 (R-SUB-2, R-SUB-11, R-API-3). A failed local save of a known quota answer keeps reads for that token held until the exact answer is saved and its own reset is due. Receipt checks stop their remaining requests and concurrent submissions for the same token as soon as quota exhaustion is known, including before the check returns and while its evidence transfers to the queue owner.

- Amend planned recognition delivery: permit conditional local Ollama and explicitly requested first/additional model downloads; user installation is a last resort if bundled delivery cannot be implemented acceptably. Local-only inference, optional AI, private child ownership and exact admission gates remain; no backend or download feature is implemented by this policy change (R-VLM-6/7/12; ADR-0013).

- Show the immutable target, row values and attempted observation date through **Inspect original attempt** for partial submissions before recording row decisions (R-SUB-9, R-UI-1:reports).

- Resolve partial submissions row by row with exact positive receipt proofs, typed failure provenance and preserved original transport history. Explicitly copy only resolved not-accepted rows into a separate unreviewed Draft; row-specific ordering and accepted priors commit atomically with history. Schema 12 requires the coordinated database/settings backup; settings remain schema 6 (R-SUB-9, R-SUB-11, R-UI-1:reports, R-VAL-7).

- Add an offline supplied-geometry panel tool with upright perspective crops, source transforms and conservative full-width header-and-upper-region masking before filtering. Dumps are bounded and exclusive; automatic locate and calibrated text/tone analysis remain open (R-OCR-2, R-CAP-7, R-SUB-7).

- Resolve unknown submissions through explicit received/not-received decisions or verified read-only evidence while keeping the original uncertain attempt. A separate new-Draft action preserves the original observation and values for complete review; schema 11 requires the coordinated upgrade backup (R-SUB-9, R-UI-1:reports, R-SUB-4).

- Record the 2026-11-04 owner verification of all seven existing public corpus transcriptions. Values, clipped-card boundaries and images are unchanged; historical experiments retain their original verification state and hashes, and recognition accuracy remains unmeasured (R-QA-1, R-QA-3).

- Save manual field commits together with explicit takeover, Add commodity and context changes so one interaction cannot lose another row's input. Preserve unrelated invalid text and bind save results to their exact request across Draft selection and retries; a refused batch saves nothing (R-MAN-2, R-MAN-3, R-UI-16).
- Add explicit keyboard-accessible reveal/hide controls and persistent credential-confusion guidance to the shared UEX setup form. Show typed account feedback with distinct icons and semantic theme colours while preserving token, storage and connection error actions, masked defaults and session/fallback choices. Explicit focus reveals the Settings account header, while passive feedback preserves keyboard focus and page position (R-API-4, R-NF-4, R-UI-17).
- Group existing Settings preferences into named single-column topic panels with one heading each and inline feedback. Invalid SCU saves reveal their explanation; saved values, tighten-only validation, explicit actions and busy guards are preserved (R-UI-7, R-UI-17, R-NF-5).

- Present offline open-source licences in a bounded, keyboard-selectable component browser with exact upstream SPDX declarations, attribution and all bundled licence/notice files. Share a wrapped, selectable, read-only text viewer with the full GPL dialog, including keyboard scrolling and copying at 200% scale (R-UI-17, R-UI-18).
- Style existing manual price/SCU and stock-tolerance inputs with exact-string right-aligned Mono numerals, muted aUEC/SCU, SCU and % unit suffixes and unit-bearing accessible names. Preserve explicit reference takeover, field-leaving commits and saved tolerance validation; wrap whole numeric input groups in narrow views (R-MAN-2, R-UI-7, R-UI-17).

- Recognise navigation and review states by their outline icons and labels. The desktop and offline preview use Tabler Icons 3.58.0 and a Tallyline gamepad-off symbol. IBM Plex Sans and JetBrains Mono NL remain the text faces (O-151, R-UI-4, R-UI-17, R-UI-18).
- Compose every existing page within a persistent top bar, responsive sidebar or rail, scrollable content and bottom status. Preserve setup guards, account choices, reference warnings and update actions across views, with expandable endpoint details (R-UI-7, R-UI-8, R-UI-16, R-UI-17).

- Use the approved fixed-colour Line mark for native window identity and packaged desktop icons. Provide durable project-logo, avatar and social-preview exports for manual GitHub upload (R-UI-9, R-DOC-1).
- Apply approved semantic typography with explicit line heights in reference-browser headings, manual review/confirmation, action labels and existing widgets, alongside small-corner theme/widget styling, with visible keyboard button focus and theme-correct confirmation scrims. Current manual-review prices/SCU and confirmation values use strong/large exact grouped Mono numerals; reference/delta details retain regular Mono, explicit delta signs and compact percentages; full shell/table adoption and native visual acceptance remain in progress (R-UI-7, R-UI-10, R-UI-11, R-UI-17).

- Follow the project repository transfer to `tallyline-sc/tallyline` for optional release checks, About source/release links and packaging source information (R-NF-7, R-UI-18, R-DOC-4).

- Preserve successive read-only account-check results across SQLite reopen and restart, including independent receipt checks and queue acknowledgement. Permanent refusals retain a typed correction action and their safe technical code (R-SUB-2, R-SUB-9, R-SUB-11).

- Preserve safe unknown UEX codes and account pauses independently of unavailable or partial receipt evidence. Explicit queue acknowledgement does not replay the originating uncertain Report (R-SUB-6, R-SUB-9, R-SUB-11).


- Allow a previously validated account to release reviewed Reports to the persistent queue while offline. Sending waits for validation in the current session, and replacement credentials close release and sending until accepted (R-API-7, R-SUB-2).
- Extend the optional Game.log witness to the exact MIC-L2 Long Forest Station and Orbituary terminal pairs and Astatine, Carbon, Copper, Diamond, Potassium, Scrap and Waste. The same validated build and default-off privacy boundary apply; the log supplies no reported prices, quantities or status values (R-OCR-20).

- Verify rebuilt Development MSI/ZIP/deb/tar.gz packages, exact preferred-source inventory, legal terms and fixture boundaries. Keep shared libraries as non-executable data in portable archives written on Windows, with independent format-reader and actual artefact red/green. These recorded Development tuples do not establish Windows OS isolation, installed acceptance or authenticated releases (R-NF-2:installers, R-DOC-3, R-DOC-4, R-SEC-8).

- Add fifteen balance-redacted Orbituary corpus captures with manual Buy and Local Market Value transcriptions, long names, literal warning markers and explicit clipped-card boundaries; recognition accuracy remains unmeasured (R-QA-1, R-QA-3).

- Add four balance-redacted MIC-L2 Long Forest Station corpus captures with manual transcriptions and explicit clipped-card boundaries; recognition accuracy remains unmeasured (R-QA-1, R-QA-3).
- Reject mutation scores contaminated by known independent test/build infrastructure failures using retained cause logs. Preserve genuine domain-error test failures and the frozen score floor; handle the pinned tool's explicit empty selection without inventing a measured score (R-SEC-1, R-DOC-3).

- Added bounded headless `--build-info` before native bootstrap. About, logs, UEX identity and update comparison share fixed Development `0.0.0` or complete compile-time tag metadata; invalid or partial metadata refuses startup. Bounded source-job receipts bind compiled metadata and executable hashes into protected staging before fixture access; signed-tag/CI authentication and final package acceptance remain release gates (R-NF-11, R-API-7, R-UI-18, R-SEC-8).

### Fixed

- Preserve provably safe skewed terminal titles with full-width supporting-edge source-cell privacy before both filters. Refuse unsupported header labels; supplied-panel geometry and dumps use schema 2, requiring reviewed regeneration of schema-one inputs (R-CAP-7, R-SUB-7).

### Added

- Duplicate a permanent client-review refusal once into a separate unreviewed Draft, preserving original history and renewing review/screenshot decisions. New-capture refusals have no copy action; schema16 requires a coordinated database/settings backup before upgrading (R-SUB-11, R-SUB-10, R-VAL-7).

- Explicitly send the ready rows of a mixed-cooldown Report as a separate released Report while preserving confirmations, observation time, screenshot evidence and optional affinity. Both replacements repeat normal send checks; original history remains intact (R-SUB-4). Database schema 15 requires a coordinated backup.

- Recover from UEX refusals with bounded safe retries, durable queue-wide account/API-change/quota fences, explicit strictly-newer-release version recovery and Retry now and report-fixable Draft findings. Production refusals with uncertain prior rows stay held for read-only receipt checks; schema 10 requires a coordinated backup, while partial-row resolution and daily-quota reset scheduling remain separate gates (R-SUB-2, R-SUB-6, R-SUB-9, R-SUB-11, R-API-7).

- Release reviewed manual Reports through a durable serial queue with fixed account/mode, fresh checks, restart recovery, passive history and unsent cancellation. The onboarding test uses dry-run mode; database 9/settings 6 require coordinated backups, and uncertain sends never replay automatically. Native and approved real-service acceptance remain pending (R-SUB-1, R-SUB-2, R-SUB-3, R-SUB-8, R-SUB-9, R-VAL-7, R-UI-1:reports, R-API-7).

- Add the source foundation for versioned local-VLM transcription and shared exact numeric parsing, with bounded format failures and one explicit truncation retry. Desktop inference and report fusion remain pending (R-VLM-5, R-VLM-10).

- Correct unnecessary MSI file-language defaults and the Debian launcher's missing optional icon reference, with actual prebuilt artefact red/green and independent historical package inspections. Current-source freeze, Windows OS isolation and installed/release acceptance remain separate gates (R-NF-2:installers, R-DOC-3, R-SEC-8).

- Serialise OCR test-executable preparation with all probe spawns and clean owned fixtures after setup/spawn errors. Model-free subprocess contracts retain their refusal checks; the historical Linux writable-handle cause and separate Windows linker failure remain unproved (R-SEC-7, R-SEC-8, R-NF-12).

- Add guarded manual SCU review with provisional 20 % / 16 SCU bands, independent tighten-only Settings, durable value-bound confirmations and F8/Shift+F8 targets. Database schema 8 and settings schema 5 migrate after coordinated backups; complete release/submission and native visual acceptance remain pending (R-VAL-2, R-VAL-7, R-UI-10, R-UI-11, R-UI-12, R-NF-5, R-NF-11).

- Add masked support-preview and private JSON-export foundations with bounded application-log tails. Desktop diagnostics, rotating logging and the complete support-export flow remain in progress (R-NF-6, R-UI-15, R-DOC-2).

- Add sealed prebuilt MSI/Debian assembly adapters, original-term DEP-5 output, safe Debian layout and leak-safe tool-log retention. A core CRT probe passes actual WiX validation and read-only engine cases; final protected application packages and installation acceptance remain pending (R-NF-2:installers, R-DOC-3, R-SEC-8).

- Add credential-free public UEX field/type/code checks and a default-off, main-only weekly workflow. Output excludes response values, and observed drift fails visibly without automatically changing the baseline (R-API-5, R-DOC-2).

- Bind every workspace manifest during legal source freshness checks, including feature-only changes with unchanged lockfile bytes; retain verified existing Rust/ORT source offers without helper binaries (R-DOC-3, R-SEC-8).

- Verify actual source-archive file evidence and exact native source scopes before sealing fixture insertion; reject stale legal source bindings in the normal check. Protected installer and actual token-format acceptance remain pending (R-DOC-3, R-SEC-8).

- Pin exact target legal catalogues during prebuilt verification and reject source archives that differ from their unpacked source; complete native source and protected installer acceptance remain open (R-DOC-3, R-SEC-8).

- Add explicit-band read-only SCU assessment and tighten-only policy evaluation. A read-only corpus sensitivity command records a provisional 20 % / 16 SCU recommendation without claiming OCR accuracy; broader empirical validation remains open (R-VAL-2, R-UI-10, R-UI-11).

- Prebuilt staging now seals approved native/model/font resources and binds delivered legal text to its catalogue before token insertion. The IBM font licence retains its original upstream encoding; protected installer acceptance remains pending (R-DOC-3, R-SEC-8).

- Prebuilt distribution helper foundations validate release-version syntax and approved packaging tools, write plain archives and detect harmless fixture leaks without echoing values. Complete protected installer and installed-system acceptance remain pending (R-NF-2:installers, R-NF-4, R-SEC-8).

- Add explicit developer-only Tiny/Small/Medium OCR research pairs with exact model/dictionary bindings and private experiment receipts; production profile selection and real hardware acceptance remain open (R-OCR-1, R-SEC-7; ADR-0012).

- Add fixed Small OCR model/dictionary/native data, private Windows load and mapped CRT checks, immutable model snapshots and a bounded synthetic tensor diagnostic. Desktop OCR, Linux, production worker lifecycle and installation-profile acceptance remain in progress (R-OCR-1, R-SEC-7, R-SEC-8, R-NF-12, R-NF-13).

- Prepare local OCR telemetry mitigation before startup through a bounded relaunch of the same executable, without requiring a separate launcher or mutating a running multithreaded environment (R-NF-12).

### Added

- Review manual prices and statuses with exact reference prices, age, unit/percentage differences and counters; F8/Shift+F8 visits required decisions and a separate dialog approves the displayed value. Approvals and unreviewed/revoked state survive restart through backup-gated schema 7; passive reassessment preserves USER values and existing status decisions. complete release/submission remains pending (R-VAL-2, R-VAL-2a, R-VAL-7, R-UI-10, R-UI-11, R-UI-12, R-NF-11).

- Confirmed private manual attachment regions now survive restart and deletion of the original; changed or missing working copies block attachment use. Dated screenshot requirements are remembered per validated account and can be explicitly cleared, with controls in Manual Report and a schema-six backup-gated migration (R-MAN-5, R-SUB-7, R-CAP-7, R-VAL-6).

- Keep a persistent warning for writable Linux data directories with broad permissions instead of treating the warning as a fatal storage error. Actual read/write failures still stop storage startup, and credential fallback remains strictly owner-only (R-NF-5, R-NF-4).

- Add masked UEX account setup during onboarding and in Settings, with read-only validation before saving, a packaged-token/own-token choice and explicit session-only credentials. Linux offers a warning-confirmed private-file fallback only when Secret Service is unavailable; local browsing remains available, and real-provider/visual acceptance remains pending (R-API-4, R-API-7, R-NF-4, R-VLM-12).

- Add a developer-only portable Small image/textline reader with DB boxes, original-raster crops, lazy session reuse and explicit idle cleanup. Desktop screenshot recognition and full installation-profile acceptance remain in progress (R-OCR-1, R-NF-3).

- Run the headless OCR diagnostic through an owned worker that verifies below-normal OS priority before its task starts. Production OCR scheduling remains in progress (R-NF-3).

- Preserve manual status approvals, revoked decisions and keyboard-review state across restart at the application boundary. Schema-four migration requires a coordinated backup; complete release remains in progress (R-UI-12, R-VAL-7, R-NF-11).

- Added shared bounded PNG/JPEG/BMP intake with explicit colour conversion, full-precision 16-bit PNG handling, HDR/unsupported-colour advice and original-size findings after integer box reduction. The capture UI and recognition pipeline remain in progress (R-CAP-8, R-OCR-17).
- Reference failures now show the last non-JSON HTTP status, validated Cloudflare Ray and UTC observation time without retaining HTML or changing cached data. HTTPS and same-origin checks precede every request; credentialled technical host overrides require explicit confirmation and disclosure (R-API-3, R-NF-4).
- Added persistent manual commodity Drafts with explicit terminal, side and environment choices, keyboard field entry, aged UEX references and explicit takeover. Draft edits survive restart without credentials; schema-three storage migrates after coordinated backups. Shared validation and submission remain in progress (R-MAN-1, R-MAN-2, R-MAN-3, R-MAN-6, R-NF-11).

- The desktop reference worker now loads SQLite data before network responses, rechecks versions at startup and fetches terminal priors on opening. Failed saves retain old visible records; closing cancels pending GETs and joins the cache owner before releasing the writer lease (R-API-1, R-API-2, R-UI-13, R-NF-10).

- Per-terminal LIVE priors retain exact prices and SCU, container sizes, status and source age across restarts, with independent 30-minute freshness and bounded ten-terminal requests. PTU contains no borrowed LIVE priors (R-API-1, R-API-5, R-API-6).

- Added environment-specific terminal and commodity browsing with searchable cached records, passive refresh status and endpoint ages. Channel-to-UEX mapping controls save before applying and remain independent of the optional Game.log witness; cached records now load before HTTP and refresh on the app-owned worker. Global staff notices are capped literal text, and resolved reference failures clear without hiding settings errors (R-API-1, R-API-2, R-API-6, R-CAP-3a, R-UI-8, R-UI-13, R-UI-16).

- Cached UEX submission switches, commodity tolerances and bounded staff messages remain available offline. Submission closure leaves browsing usable; parameters refresh daily and require a fresh observation before sending (R-API-1, R-UI-8, R-SUB-5).

- Cached commodity averages retain exact buy/sell values and terminal container limits. SQLite schema 2 backs up old data before migration, preserves vocabulary and fetch times, and removes the ambiguous legacy average without introducing LIVE values into PTU (R-API-1, R-API-6, R-VAL-2a, R-NF-11).

- Game-channel mappings persist independently of the optional Game.log witness in settings schema 4. Migration preserves release-check preferences and backs up old settings before replacement (R-CAP-3a, R-NF-11).

- Added exact decimal price/quantity value types and enabled environment/static Windows proxy support in the UEX adapter. PAC and per-protocol Windows proxy lists remain unsupported; desktop reference-data wiring is still in progress (R-API-3, R-API-5).

- Added optional daily GitHub release checks, off by default, and a persistent dismissible release-notes link. Offline or invalid replies remain passive; checks never download or install updates, and the permission, last attempt, validated notice and dismissal survive restarts in settings schema 3 (R-NF-7, R-UI-16).

- Added an optional, default-off Game.log witness with channel selection, safe unavailability reasons and sanitised facts in Settings and the offline eval tool. Only the documented build and finite mapping allowlist are accepted; logs never supply reported prices, quantities or status values, and settings migrate forwards to schema 2 (R-OCR-20, R-NF-5).

- A second installed or portable launch activates the existing window through local IPC. Both writer locks remain held for the application lifetime; failed activation shows an already-running notice and never starts another writer (R-NF-10).

- Added the native desktop shell with first-launch onboarding, dark, light and high-contrast themes, offline legal notices and persistent application settings. The workspace and Settings have clear Home/Done navigation, and Settings failures remain visible without taking focus; installed and portable builds keep state in their documented directories (R-UI-7:theme, R-UI-8, R-UI-16, R-UI-18, R-UI-19:app, R-L10N-1, R-NF-2:portable, R-NF-5, R-NF-8).

- Offline corpus inspection reports schema-v2 conditions, expected values, frozen reference metadata, sample readiness and unavailable inputs. Anchor annotation writes a separate unverified proposal, and a contributor capture guide explains reproducible ladders and privacy protections (R-QA-1, R-QA-3, R-DOC-1).

### Fixed

- Give the Game channel directory input the same accessible name as its visible label (R-UI-17a, R-OCR-20).

- Settings migration with an existing SQLite database now creates one integrity-checked database/config backup set before replacement. Backup failure stops startup processing and preserves the previous files (R-NF-11).

- Backup retention preserves the newly created snapshot when the clock moves backwards and retains the newest three completed creations across restarts. Failed backups and timestamp collisions leave existing snapshots untouched (R-NF-11).

- Update-check timestamps outside the settings format are refused without panicking or replacing saved preferences (R-NF-7, R-NF-5).

- Settings upgrades require a successful backup before replacement. The bootstrap without a database preserves exact previous settings and retains the last three recognised backup sets; a database requires coordinated backup (R-NF-11).

- A second launch restores a minimised window even when no view is being drawn. Ordinary background results remain unable to restore or focus it (R-NF-10, R-UI-16).

- OCR test fixtures retry transient Windows directory-allocation denial within their existing limit, without skipping assertions or changing product storage behaviour.

- Open-source licence rows show the documented elected option while retaining the upstream declaration and every original legal text; stale or incompatible elections fail generation (R-UI-18).

- Invalid onboarding values now report the actual rejected JSON value and default without exposing unrelated account settings (R-NF-5).

- Installed Windows data and Linux logs now use the dedicated directories required by the storage specification; portable paths retain their separate layout (R-NF-5).

- About identifies the fixed development package version together with the OS and architecture (R-UI-18).

- Theme changes now repaint the native root surface and text together, including dark/light/dark transitions. The offline licence catalogue excludes Apache boilerplate from copyright-holder metadata and preserves the actual AccessKit source attribution.

### Changed

- Repository checks and generators support external Cargo output directories, preserve invocation-relative paths and isolate mutation builds per source copy. Owned-output checks refuse replacement of foreign directories (R-SEC-1).


- Require strictly local optional AI and prefer a complete supplied recognition profile. Corrected 2026-11-04: ADR-0013 qualifies the earlier absolute no-separate-Ollama/no-later-setup promise with the owner-authorised conditional fallback and requested model acquisition. Runtime/model/hardware selection and the separate Windows OCR prerequisite remain open (R-VLM-6/7/11/12).

- Refresh the desktop UI, TLS and async dependencies to eligible stable releases while preserving the approved native boundaries and complete legal notices (R-SEC-1, R-SEC-10).

- Migrated the Pyro Gateway transcription to schema version two with unknown conditions left null; human verification is still required (R-QA-1).

### In progress

- Preserve manual attachment privacy and time decisions on Drafts, with source-hash/geometry-bound region previews and bounded background PNG encoding. Schema-five migration requires a coordinated backup; desktop controls, durable crop files, account requirement memory and release remain pending (R-MAN-5, R-SUB-7, R-CAP-8, R-VAL-6, R-NF-11).
