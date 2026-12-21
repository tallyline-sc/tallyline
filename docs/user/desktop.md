# Desktop shell

> **Doc type:** Living reference — M1 foundation. Last reviewed: 2026-12-21.

Choose **Continue** on the welcome screen to open the workspace. You can browse and prepare drafts locally. Expand **Set up a UEX account** to enter credentials or **Try a test submission** to prepare a test report. Opening either section sends nothing. Closing the account form masks both fields. The legal notices and logo stay together on the welcome screen.

**Home** suggests **Check reference data** if the selected environment has no data. Choose a channel and refresh. Once data or saved manual drafts are available, **Open manual entry** leads to the editor. Neither shortcut sends a report. **Done** returns from Settings to Home or to unfinished setup. Tallyline remembers the acknowledgement and theme. Screenshot recognition remains in development.

If a local OCR draft exists, **Saved OCR drafts** appears above manual entry. Choose **Inspect OCR draft** with its number to view the terminal, side, game channel and saved values. **Next commodity** and **Previous commodity** move between rows. Check the source below each value. It gives the page and card, or says **Entered manually**. **No value selected** means the field is unresolved. A stock of **0 SCU** is a value.

**Oldest capture** gives the initial observation time for the whole draft. **Saved on** tells you when you created it. Check the capture time for each image before opening a preview in the queue. Each source page shows its own time and how Tallyline determined it, the game channel and UEX environment, and the game version evidence available when you saved the draft. Refreshing reference data leaves these details intact.

Check the report version above the working values. Two images can have individually confirmed versions and still span a patch. An earlier time you entered also counts. If the versions disagree or a version is uncertain, check the per-page details. A separate notice shows when the latest successful UEX observation differs from the saved version. A missing published version blocks release. If **Use game version** appears, compare the named version with the capture times before choosing it. The choice applies to the whole draft. Tallyline saves it locally and keeps each original reading. A patch change, a revised time or a different set of images can require another check. Selecting a version sends nothing. If Tallyline rejects a refresh because the clock moved backwards, the previous version warning remains visible alongside the clock warning.

Choose **Enter an earlier time** to correct the observation in UTC. Check the date carefully before you choose **Save earlier time**. You can only move the time earlier. The draft keeps the original evidence for each page, shows the version evidence for the earlier time and clears any previous age confirmation.

When the observation exceeds your age limit, choose **Confirm observation age** only if the observation is still useful. The draft shows when the confirmation expires. A shorter limit also shortens its validity.

If a correction makes the observation more than 24 hours old, review the warning before saving that time. Pressing Enter in the time field moves focus to **Save earlier time**. Activate the button separately to save the expired time. After you save it, that draft stays read-only even if the system clock moves backwards or you restart the app. You can still inspect its original readings. Older drafts without a recorded decision use the normal age check.

The summary counts goods listed on this side that the screenshots did not show and goods seen outside that list. An unavailable comparison has its own message. A warning beside a commodity explains whether UEX had no listing at this terminal, listed the other side or could not verify the side. The numbers are UEX IDs. Tallyline adds current names from the local catalogue only when the environment matches the saved one.

Choose **Show findings at save time** to check page gaps, uncertain names and the original catalogue comparison. **Not observed** leaves the commodity’s availability undecided. **More findings** and **Previous findings** move through longer lists.

Tallyline checks selected prices, quantities and container sizes against the local references for the saved environment. A fresh reference set or a change to the comparison settings starts a new check. If the channel now points to a different UEX environment, the saved values remain visible without a comparison. The time shown is the time of the check. Press **F8** to move to the next deviation or **Shift+F8** to move back. These shortcuts leave the values unchanged and do not open an image. If the worker was unavailable, choose **Review latest saved values** to retry.

Open **Choose status for commodity** to see the local UEX codes for the saved trading side. The list starts with **No value selected** until you choose a code. After a successful save, focus returns to the same commodity’s status button. A card can show **Out of stock** alongside **54 SCU**. Keep both readings. **Clear status for commodity** removes only the code. If a saved code disappears from the catalogue, refresh the reference data or choose another code after checking the card.

**F8** visits status differences after stock and before container sizes. A difference of two or more levels needs its own **Confirm status for commodity** action. Check the code in the dialog before approving it. Changing or clearing the code removes that approval. Changing the quantity preserves it.

Choose **Show original cards** and open the masked page. Choose **Use these container sizes** on a card with a complete size reading. The draft shows the sizes, page and card number for that commodity. Choose another card to replace the whole set or **Omit container sizes** on the selected card to remove it. Your price and stock decisions stay unchanged.

A different set counts as a minor deviation when the reference is current. The terminal limit warning is separate. When the draft says **Not sent – no sizes adopted**, the sizes below are for reference only. Check their source and age before comparing them with the original card. Omitted sizes do not count as differences or add a stop to F8 navigation.

The summary counts price and stock fields separately for every commodity row. **Compared** includes matches. **No comparable reference** means the available data cannot establish a deviation. **Inconclusive** means the calculation could not give an exact result. **Unset** means you have not chosen a value. A stock of 0 SCU is a value. Only compared fields contribute to the deviation counts.

For a major difference, choose **Confirm price for commodity** or **Confirm stock for commodity**. Check the commodity number, exact value and comparison. When the value comes from a card, check its masked detail in the dialog. While it loads, press Escape or move focus away to cancel the request. A typed value has no linked detail.

**Cancel** or **Escape** leaves the decision open. **Approve this exact value** saves a local confirmation for that field alone. If both price and stock differ greatly, review each separately. You can confirm a stock of 0 SCU. Changing or clearing an amount removes its confirmation. If the comparison changes before saving, check the latest figures. This does not release the report or send data to UEX.

Choose a linked price, stock quantity or set of container sizes to open its masked page. With the keyboard, press Enter or Space. To browse pages independently, use **Previous source page** or **Next source page**, then **Show masked page**. Use the zoom and direction buttons under each panel to inspect the location and the shop separately. Changing the page or commodity hides the images.

If you have more than one saved OCR draft, open **Compare saved drafts**. Use **Next draft to compare** to find another draft, then choose **Compare with OCR draft** with its number. Choose drafts with the same terminal, trading side, game channel and UEX target. The comparison shows the total number of pages, the earlier observation and any warning about game versions.

Use **Next difference** and **Previous difference** to check each commodity’s price, stock, status and container sizes. Each value carries its draft number. Matching values can have different sources. The comparison leaves both drafts unchanged.

Choose **Check combined page order** to check for gaps using the saved masked images. Use **Next combined page** and **Previous combined page** to see each page’s original draft and page number. Gap notices use the combined numbers. Pages without a measurable scrollbar appear last. In that case the overall coverage is unknown. Even when the scroll track has no gaps, check the section headings and the goods at the page edges separately. Choose **Hide draft comparison** to close it.

## Add queued images to a saved OCR draft

Choose **Save local draft** after checking one image or a pair. Tallyline lists open drafts for the same terminal, market side, game channel and UEX environment within the grouping window. Choose **Compare with draft** beside the number you want to keep. This leaves every image in the queue.

For each difference, choose **Use value from draft** or **Use queue value**. A missing selection clears that field. Zero stock is an explicit value. If only one source lists a commodity, Tallyline keeps that row automatically. Check the total page count in the comparison. Choose **Review merge** to check the destination and the earlier observation time. Use **Back to differences** to revise your choices.

Choose **Add images to draft** to confirm. Only the reviewed images leave the queue. Open the updated draft on **Home** to check age, versions, sections and the catalogue. Tallyline sends nothing to UEX. **Cancel** returns to the worksheet. To keep all drafts separate, choose **Create a separate draft** in the list of matches.

If the worksheet or a matching draft changes, compare again. Tallyline checks all masked images and the 24-hour age limit before saving. A failed transfer leaves the draft and the queue intact.

## Merge two saved OCR drafts

Open the draft whose number you want to keep. Choose **Compare saved drafts** and select the other draft. For each difference, choose **Use value from draft** with the number you want. Choose the price, stock, status and container sizes independently. Selecting **No value selected** clears that field. Zero stock is a value. If only one draft lists a commodity, it keeps its values automatically.

Choose **Review merge** once you have resolved every difference. Check which draft will close and the earlier observation time. **Back to differences** lets you change your choices. **Hide draft comparison** leaves both drafts unchanged and clears those choices.

**Merge into draft** moves all pages into the open draft and removes the second entry. Only the chosen working values remain. You can still inspect the original cards. Tallyline checks both drafts and all masked images before saving. A failed check leaves both drafts in place. Reopen changed drafts before trying again. Neither observation can be over 24 hours old.

The merged draft keeps the earliest observation, even across a gap in capture time. Check the game versions, age, sections and catalogue again. This action sends nothing to UEX.

## Split a saved OCR draft

Open a saved draft with at least two captures and choose **Split OCR draft**. Tallyline sorts captures by time. **Keep one more capture** and **Keep one fewer capture** move the split point. With two captures there is only one possible split. Check the original page numbers beside **Last page kept** and **First page moved**. They can differ from the order on the shop screen.

Choose **Cancel split** to leave the draft unchanged. **Save as two drafts** keeps the earliest captures under the original number and assigns the later ones to a new local draft. Both changes are saved together. Nothing is sent. If the draft changed, reopen it to see the latest values. A draft past the 24-hour limit cannot be split.

Open each draft to check its values. Selections from an image follow that image. If a commodity appears in both drafts, typed prices, typed stock and the chosen status stay in the original. Otherwise these entries follow the commodity. Both drafts keep any earlier observation time you entered. Check age, section headings, clipped goods and the catalogue again. Group hints about clipped goods have no page number and are cleared on splitting.

## Inspect and edit a saved OCR draft

Choose **Show original cards** on a source page to check the readings behind the draft, including excluded cards and values you did not select. The counter skips clipped cards. The page and card label keeps the original screen position. **Previous original card** and **Next original card** change the reading without opening any files. With the masked page open, focus the commodity, price, quantity or cargo sizes to see its source region. **Back to field** returns to the reading. Navigation leaves your choices unchanged.

If the local terminal data specifies a maximum container size, a warning on the original card identifies readings above that limit. Check those sizes against the masked image. The warning can change after a reference update. It leaves the original reading and the price and stock totals unchanged.

To change a working value, expand **Show original cards** and open the masked page. Once both areas are visible, choose **Use this price** or **Use this stock** for the listed commodity. Each choice saves just that field locally. You can take the price from one page and stock from another. The selected card identifies itself as the current source. Excluded cards and uncertain amounts have no selection button. A price must be positive. Stock can be zero.

To type a correction, choose **Edit price** or **Edit stock** for the commodity. The field starts with your saved value. Use the decimal separator for the language in which you start typing. Leave out thousands separators. Choose **Save working value** to keep the change or press Escape to discard it. Tab moves focus without saving. Enter on a valid change moves focus to the save or clear button. Press it again to apply the change. Undo stays within the current edit. If saving fails, the input stays available for inspection.

To remove a value, empty the field and choose **Clear working value**. For a known empty shelf, enter **0** as stock. An empty field leaves stock unknown. A correction never overwrites the original cards.

Changing or removing a price clears its deviation confirmation. A change of stock or switching between two sources with the same price preserves that confirmation. Selecting a source does not confirm recognition quality, release a report or contact UEX. If Tallyline cannot verify the save, reopen the draft to check which value was saved.

A pencil marks a value you entered. An eye with a question mark means the recognition confidence has not been assessed. Check the original even when the amount matches the reference. The edit symbol marks a field that needs a correction. A zero price needs checking, while zero stock is valid.

A fork marks distinct possible readings. For example, a leading character that resembles a currency symbol can produce two different prices. Compare both amounts with the masked detail. When several areas contribute, compare the numbered areas in reading order. Two areas can show the same amount. None is automatically selected. The separate Δ badge describes the difference from a reference.

The list follows the first appearance of each commodity across the source pages. With the matching page open, focus the price, stock or selected sizes to see the outline and enlarged detail. Activating a linked value moves focus to **Back to field** once the page loads, provided focus is still on the value. Press Tab to reach **Enlarge detail** or activate **Back to field** to return to the value. Use **Enlarge detail** and **Reduce detail** to change the magnification. When the digit height is unclear, check the size yourself. A typed value or a manually chosen status has no linked detail. Focusing it hides the previous field’s crop. Moving focus never opens another file.

If the masked file is unavailable, you can still read the saved values. Choose **Retry masked page** to check the file again. Tallyline never opens the original screenshot as a substitute.

**Close OCR draft** closes the view and keeps the saved data. Opening a draft sends nothing. If opening fails, close the entry and try again. A list error leaves the manual controls available. Choose **Save local draft** in the preview for [one image](#review-one-shop-image) or [two compatible images](#compare-two-shop-images). If a save changes the order of the list, the page follows the draft you have open.

## Workspace settings

Open **Settings → Language** to choose **Follow system** (default), **English (UK)** or **Deutsch**. The language changes after saving. Your game language stays the same. See [Languages and accessibility](languages-and-accessibility.md) for number entry and date formats.

Open **Settings → Text and controls** and choose 80%, 100% (default), 125%, 150%, 175% or 200%. The whole interface changes size after saving and uses that size the next time you start Tallyline. If saving fails, the previous choice stays in effect. Ctrl + Plus and Ctrl + Minus temporarily zoom in or out. Choose your saved percentage again to restore it.

Settings groups Language, Theme, Text and controls, SCU review tolerance, Submission mode and observation age, Release updates, UEX environment mapping and Game log witness in one scrollable column of named topic panels. The safety controls are directly available. SCU tolerance changes apply only through **Save SCU tolerance**; an invalid save reveals its inline explanation and preserves the saved settings. Selecting a game channel and enabling the read-only witness remain separate explicit actions.

Choose **Settings** to select Follow OS (the default), Dark, Light or High contrast. Follow OS reacts to toolkit light/dark theme events; when no system value is available it uses Dark. An explicit choice overrides those events. Automatic Windows high-contrast detection remains part of the M4 platform acceptance checks; High contrast can be selected manually here. A selection is applied after it has been saved. **Help → About** shows the copyright, the compiled version and platform (Development `0.0.0` for local builds), warranty and redistribution notice, full GPL text, source links and Fan Kit unit. **Open-source licences** reads the generated list bundled with the application and makes no network request. A missing or unreadable list shows an error message and does not prevent startup. A source link opens the system browser only after it is clicked. Select a shipped component with the pointer or Up/Down; Home/End move to the first/last component. The detail shows its version, elected licence, upstream SPDX declaration when supplied, attribution and source link. Choose a licence or notice file to read its complete text. Tab from the component list focuses the wrapped read-only document; arrows and Page Up/Down scroll, and Ctrl+A then Ctrl+C copies the complete selected file. The GPL dialog uses the same viewer. Component selection survives closing and reopening the licence browser. Corrected 2026-11-03: source and release links use [tallyline-sc/tallyline](https://github.com/tallyline-sc/tallyline), including the optional release check; the project repository has transferred to that organisation.

Added 2026-11-03: the native window uses the fixed-colour Tallyline Line icon in every theme. Packaged desktop metadata uses the same mark for the Start menu and installed-programmes entry on Windows and the application launcher on Debian. The [branding folder](../../branding/README.md) contains project logos and prepared GitHub avatar/social-preview files for manual upload. The artwork is separate from the Fan Kit unit.

The top bar shows Tallyline, the actual test/production mode and mapped UEX environment. Navigation uses a labelled sidebar when space permits and a compact icon rail in narrower windows. Hover an icon for its name or reach it with Tab and activate it with Space. Home remains unavailable until onboarding is acknowledged; **Back to setup** returns to unfinished setup. The native title bar retains the window controls.

The bottom status shows the saved count, reference age, connection and save state. **Review queue** leads to outstanding decisions. A hold can clear automatically. The earliest cooldown is shown in UTC when available. Account, API and quota messages share the same route to the queue. A status prefixed **UEX:** describes a server row, separate from the local job. Account choices, actionable errors, and update notices remain in the notice area above each page. This area scrolls independently when several notices are present. Expand **Reference details** for individual endpoint ages. Page content scrolls separately. Manual input groups wrap when space is narrow. If a changed staff notice would hide the field you are typing in, the editor keeps it in view. Background updates do not change the current page or keyboard focus.

The main window’s minimum size is 800 × 640 logical pixels before magnification. At 200%, scroll to reach wrapped content. Both Fan Kit notices stay at least as large as 14 egui points at 100%, even when you zoom out. Their stored strings have no inserted line break; the layout can flow them over several lines. The logo is not tinted or modified. The existing light/dark asset mapping follows the README; the owner's kit check remains O-27.

For source builds with `CARGO_TARGET_DIR` set, find the executable under that chosen build directory instead of the default `target/`. The [source-build instructions](../../README.md#run-from-source) link the corresponding check and scratch-output commands.

### Reading price comparisons

An outlined yellow badge means a minor change. A filled orange badge means a major change that requires confirmation for a value you send. A dashed neutral mark means the terminal has no previous value. A commodity average, when available, is labelled separately. An outdated reference keeps its age. A minor change then loses its highlight, while a major change still needs confirmation.

## UEX account setup

Expand **Set up a UEX account** during onboarding to enter your secret key, or expand **Settings → UEX account**. **Continue** remains available for local browsing and Draft preparation without credentials. The packaged Tallyline app token is never displayed; if its file is absent, empty, malformed or unreadable, the form asks for your own token or a current release. **Expert: use my own app token** overrides a packaged token. A refused built-in token offers the same update/own-token actions.

The hint below **UEX secret key** distinguishes the key from an RSI password and the UEX app token. **Show key / Hide key** and **Show token / Hide token** explicitly reveal or mask only the values you entered. Fields start masked; replacing, clearing or validating inputs masks them again. Tab also reaches the **UEX account** expander in the expanded Settings page. Its header scrolls into view only on explicit focus; account feedback preserves control identity and focus without following passive layout changes. Tab reaches each field and reveal action; clipped credential, session, validation and fallback controls scroll into view only when they gain focus. Account feedback uses distinct icons and text, with theme colours for missing/refused keys, an account not allowed to submit and successful validation. Connection, token and secure-store failures keep their own messages; they do not imply an account ban.

**Validate credentials** makes only read-only account and token checks. The accepted username appears only after validation and the selected save succeed. A failed replacement leaves the previously accepted account intact. **Keep credentials for this session only** avoids durable saving and requires entry again after exit. Saved values are never filled back into the form. Startup revalidation preserves the last successful identity while offline and persists known account refusals without opening a provider prompt. Credential work runs off the UI thread; failures stay inline and never open a background dialog or take focus.

Windows uses the owned local-machine Credential Manager entry. Linux uses the authenticated local Secret Service. Only when that service is unavailable, and a private fallback location has passed ownership, permission and filesystem checks, does the form offer the plaintext warning and **I understand: use the protected local file**. Confirmation is required before reading or writing that file, including after a restart. A locked, malformed or uncertain OS-store result never selects the fallback. You can always choose session-only credentials instead.

The fallback file is `<durable-data>/credentials/uex-credentials`, below the durable-data directory in the table below. Its directory must remain owner-only 0700 and its regular single-link file owner-only 0600. The adapter refuses symlink traversal, changed ownership/access and unsupported filesystem types, including FAT/exFAT. It creates each same-directory temporary file exclusively with 0600 before writing, verifies the descriptor, synchronises it and atomically replaces the record. No credentials go into settings or SQLite. A failure after replacement may be uncertain; a successful load is required before another explicit durable save, with no automatic retry. Other programs running as your user can read a plaintext fallback; use only a trusted device.

The fallback accepts the checked ext-family, XFS, Btrfs, tmpfs and overlayfs profiles and verifies private creation on that actual location. Other filesystem profiles use session-only credentials. No config or database schema changes are introduced by account setup; the private credential bundle remains version one. Actual Credential Manager/Secret Service provider prompts, FAT/exFAT media, installed clean-OS and native visual checks remain pending. Optional local AI is unrelated to credential startup; no Ollama service is required.

## Recognition delivery under evaluation

Corrected 2026-11-04: image recognition must stay entirely on this computer. Prefer supplying its runtime and complete model profile. [ADR-0013](../adr/0013-conditional-ollama-delivery.md) qualifies the initial-delivery promise in [ADR-0012](../adr/0012-strictly-local-recognition-delivery.md): if custom integration becomes excessive, local Ollama and explicitly requested first/additional model downloads are permitted; user installation is a last resort only if bundled delivery cannot be implemented acceptably. AI is unavailable until any required acquisition and verification complete. AI stays optional and Off by default; startup, manual entry and classic OCR remain available without it. No Python installation is required. No engine or setup route is selected; the desktop does not yet perform recognition. [The runtime and reader comparison](../local-vision-runtime-research.md) evaluates additional OCR and local VLM combinations rather than advertising proven improvements. The existing Visual C++ Redistributable prerequisite for the planned Windows OCR runtime remains a delivery obstacle to resolve before release.

## Running a source build

Keep the committed lockfile when building. See the [desktop dependency selection](../dependency-pins.md#desktop-dependency-selection) for current versions and compatibility limits. Complete third-party legal texts remain available offline.

Run `cargo build --locked -p tallyline-app`, followed by `target/debug/tallyline --assets crates/ui/assets` (Windows: `target/debug/tallyline.exe --assets crates/ui/assets`). The `--assets` argument selects the asset directory for a source build. Packaged images keep the same `fonts/` subtree under `assets/` next to the executable; font files and their OFL texts stay separate and unmodified.

For a local image with its complete offline licence catalogue, run `cargo xtask notices` (network access is required by this explicit CI workflow, O-135), then copy `target/notices/<target>/legal/` beside the executable. The supported target names are `x86_64-pc-windows-msvc` and `x86_64-unknown-linux-gnu`.

## Windows installer and ZIP

The Windows MSI is in development. Release and clean-system checks are still pending. Both the MSI and the ZIP require the [Visual C++ Redistributable for x64, version 14.44 or later](../adr/0009-visual-cpp-runtime-as-prerequisite.md) for OCR.

The MSI installs `tallyline.exe` in `%LOCALAPPDATA%\Programs\Tallyline` for your account and creates a **Tallyline** shortcut in the Start menu. Setup adds the folder to the start of your user `PATH` if the exact entry is missing. This lets you run `tallyline` from a terminal. The system `PATH` stays unchanged. If an open terminal still uses the old `PATH`, close the terminal application and open it again.

- **Install, repair or upgrade.** The installer reuses a single existing match. It compares the full path, including capitalisation and the final backslash. The same folder written with `%LOCALAPPDATA%` or without the final backslash counts as a different entry. Duplicate exact matches stop the operation.
- **Uninstall.** The installer removes the shortcut and leaves any pre-existing `PATH` entry alone. If it added an entry and nothing else changed, it restores the original user `PATH`. If you edited the value, it removes only the entry it added when it can identify that entry uniquely. Your [application data](#state-locations) stays in place.
- **Rollback and privacy.** The installer keeps a local recovery record under `HKCU\Software\Tallyline-Installer\PathOwnership` in the Windows Registry. It can contain your full user `PATH`, including your user name and private folder names, even after uninstall. Keep it private. If setup is interrupted, leave the record in place so the installer can identify the interrupted operation.

The plain ZIP contains the application files. Extract it and run `tallyline.exe` directly. The ZIP leaves the Start menu and both `PATH` values unchanged and writes no installer journal. For portable storage, follow the marker instructions below.

## State locations

| State | Windows installed | Linux installed |
|---|---|---|
| `settings.json` | `%APPDATA%\Tallyline` | `$XDG_CONFIG_HOME/tallyline`, default `~/.config/tallyline` |
| Durable data | `%LOCALAPPDATA%\Tallyline\data` | `$XDG_DATA_HOME/tallyline`, default `~/.local/share/tallyline` |
| Logs | `%LOCALAPPDATA%\Tallyline\logs` | `$XDG_STATE_HOME/tallyline/logs`, default `~/.local/state/tallyline/logs` |
| Regenerable cache | `%LOCALAPPDATA%\Tallyline\cache` | `$XDG_CACHE_HOME/tallyline`, default `~/.cache/tallyline` |

The shell persists application preferences and the local game-channel selection and witness opt-in. Witness facts remain in memory; no raw game log or witness snapshot is written into application storage. The durable-data, log and cache directories are created and tested for the later workflows; no database is placed in the cache.

For portable mode, place `portable.marker` next to the executable. All state then lives below that executable's `data/{config,data,logs,cache}` directory. Installed builds write no state into their installation directory. A failed read/write directory self-test stays visible, stops storage bootstrap and never falls back to the installation directory. Corrected 2026-11-02: successful read/write probes on group/world-accessible Linux directories produce a persistent warning and permit ordinary settings/data startup, as required by R-NF-5; existing permissions are never repaired silently. New Linux state directories still request mode 0700. Credential fallback permissions remain a separate strict refusal gate.

## When the database cannot open

Close Tallyline before changing any files. Keep the original database, settings and completed backup sets together.

- **Newer database.** Use the Tallyline version that wrote the database or a later compatible version. When a matching backup passes the local checks, the screen shows its time in UTC. Restoring it could lose later history, withdrawal IDs, waiting periods, queue entries and processed-file records. The preview leaves the newer database in place.
- **Copied backup.** Tallyline shows the original backup time and stops before importing files or sending reports. Keep the copy separate from your last working data. Use the original working data if available. Removing the backup marker could cause duplicate submissions.
- **Unverified backup.** Keep the files and check the original backup set. An empty, inconsistent or damaged marker prevents startup.
- **Interrupted database write.** Tallyline first tries to recover a private copy on the same drive. It needs room for twice the database size plus its journal. Each file must have exactly one name. If the check succeeds, Tallyline removes the copy and lets SQLite recover the original. If the recovery notice remains, keep the database and journal together, close any other database tools and contact support. Do not remove the journal or replace either file. If a second interruption left a `rollback-check` folder, keep it private. With Tallyline closed, move the entire folder to a separate private location on the same drive before retrying. Never use a probe file as the working database. After confirming the recovered data, remove the saved check folder.

The current build cannot apply a backup or reconcile outstanding reports from it. The startup notice contains no local path or account details.

## Settings errors

Corrected 2026-12-12. For the current file versions and defaults, see [Settings upgrade](#settings-upgrade). If a preference is invalid, Tallyline names the setting and the default it used. For the interface size, SCU thresholds and observation age it also shows the rejected number and unit when safe to display. The message omits paths and free text. Other valid settings stay in effect. A failed save keeps the active choices unchanged. Malformed JSON and filesystem errors stay visible. Correct or move the affected file before retrying.

Version-one files load with the witness off, and version-one and version-two files load with release checks off. Tallyline backs up the exact prior settings before migration. When no database exists, this is a settings-only backup. A failed backup leaves the old settings untouched. Tallyline keeps the newest three completed backups even when the clock moves backwards or the app restarts. Older builds refuse the newer schema. Writes preserve other sections and replace the prior file atomically after syncing a temporary file in the same directory. An unsupported schema is never overwritten. An update-check time beyond the supported settings range is refused without replacing saved preferences.

Background results update the status area and persistent notices. They open no dialog and do not raise, restore or focus the window. The shell repaints on input and channel results; it uses static progress text and no spinner or continuous animation. It does not inspect game memory, inject input or create an overlay.

For example, a persisted onboarding value `"true"` is a string, not a Boolean.
The visible issue identifies `settings.onboarding_complete`, the rejected
`"true"`, and default `false`; unrelated account fields are not included.

Where the project has explicitly elected one dual-licence option, its licence
row shows that selected SPDX expression. The bundled catalogue separately
retains the upstream declaration and every complete original legal text.

## Optional local Game.log witness

Open **Settings → Game log witness**, enter the directory of the game channel containing `Game.log` and `build_manifest.id`, and choose **Use channel and switch witness off**. Then select **Enable read-only Game.log witness**. Access is off by default; selecting another channel revokes the old opt-in. **Refresh witness facts** reads the selected files once on the background settings worker. Both files must be regular files. If either filename is a symbolic link or a Windows reparse point, the witness stays unavailable. There is no watcher or network request.

The status explains an unselected channel, unreadable files, an unvalidated build or payload, or a size limit. Settings shows the major/minor version and latest 50 sanitised buy-side observations; unknown terminal or commodity IDs remain absent. An enabled source can have zero observations when no kiosk was opened. The validated scope is build `4.10.197.2878` with branch `sc-alpha-4.10.2`, five exact terminal pairs and eleven commodity names listed in [the validation record](../game-log-validation.md). Extended 2026-11-03: MIC-L2 Long Forest Station and Orbituary join the initial stations, with Astatine, Carbon, Copper, Diamond, Potassium, Scrap and Waste. Similar names and other builds do not extend that scope.

These facts prepare later recognition resolution; this shell does not resolve or submit reports from them. The log is never a Reader. Sell captures may eventually use location only; buy-side assortment and sizes are never sell-side evidence. No price, quantity or status from any log record is retained as a reported value. The witness only provides major/minor version evidence, never a UEX patch or certainty. Capture matching, the latest preceding load and the five-minute window belong to the later resolution flow.

Raw lines, player fields, session and endpoint data never cross the parser boundary. The selected directory stays in the local settings file and is omitted from witness debug/eval output. Neither Game.log nor witness observations belong in diagnostics. Future Scan persistence and the diagnostics exporter must preserve these exclusions; those workflows are not supplied by this source implementation.

For complete sanitised observations, explicitly run `cargo run -p ocr-eval --locked -- witness --channel <directory>`. Its JSON contains only safe state/reason codes, major/minor version, UTC Unix milliseconds, allowlisted IDs and buy-side container-size sets. The manifest is limited to 64 KiB, Game.log to 128 MiB and an individual line to 16 KiB. Exceeding a limit disables this inspection rather than truncating evidence.

## Starting the app again

Installed and portable launches share a fixed per-user instance lock and local activation socket. A second launch restores the existing window, including while it is minimised and no view is being drawn. Windows may flash its taskbar button instead. If the existing instance cannot acknowledge activation within two seconds, a separate already-running notice appears. It follows the system language and opens at its own fixed size. Your saved language and size apply to the main window. Close the notice and switch to the existing window. The second launch never opens another writable application store.

The data lock is `instance.lock` in the selected data directory. Windows keeps the shared lock at `%LOCALAPPDATA%/Tallyline/instance.lock` and the socket at `%LOCALAPPDATA%/Tallyline/run/a`. Linux always holds `$XDG_STATE_HOME/tallyline/instance.lock`, with the normal `~/.local/state` fallback, even when a runtime directory is available. It additionally uses `$XDG_RUNTIME_DIR/tallyline.lock` and `$XDG_RUNTIME_DIR/tl-a` when that directory is absolute, owned by the user and 0700. Otherwise it uses `$XDG_STATE_HOME/tallyline/instance.lock` and the private `run/a` directory/socket there, with the normal `~/.local/state` fallback. Portable mode does not move these per-user locations. Launches share the normal per-user state root. Different runtime environments still exclude a second writer, but may show the already-running notice instead of activating a differently located endpoint. Independently overriding HOME or XDG_STATE_HOME is outside this discovery guarantee. A socket pathname that exceeds the OS limit is refused visibly.

Crash recovery releases OS locks automatically. The next lock holder removes the stale socket; no manual lock-file deletion is needed. Do not delete lock files while an instance is running.

## UEX proxy support under implementation

The UEX adapter uses proxy environment variables and Windows static Internet Settings through the system-proxy feature. Tallyline does not alter those settings. PAC/autodiscovery and per-protocol Windows ProxyServer lists are not supported by the current upstream path; full system-proxy acceptance remains pending.

Corrected 2026-11-01: the native reference worker now makes credential-free GET requests to the primary UEX host, `api.uexcorp.uk`. It publishes the local cache before refreshing and keeps browsing available when a request fails. The earlier statement that the desktop made no UEX requests described the shell before this worker was connected.

## Release updates

In **Settings → Release updates**, enable **Check for release updates daily** to check the public Tallyline GitHub Releases endpoint. It is off by default. Only the request and app name/version are sent; no UEX credentials, paths or observations are included. The preference and last attempted check persist across restarts. Failed attempts count towards the full 24-hour interval, and moving the clock backwards delays the next check. The app checks at startup when due, after opt-in, and while open once the interval elapses.

A newer standard release appears as a persistent notice with **Open release notes** and **Dismiss update notice**. Only clicking the link opens your system browser. Drafts and prereleases are never offered. The notice and unavailable status never open dialogs, focus or restore the window; core work remains available offline. Disable the setting to stop future checks and hide the notice. An already-started request can finish, but its result stays hidden while checks are disabled. There is no automatic download or installation. The validated available version survives restarts without another request. Dismissing the notice also persists, and the same release stays hidden on later checks; a different newer release can be offered. Installing that version or a newer one resolves its cached notice. Invalid saved version tags are discarded with a settings error and never open arbitrary links.

Corrected 2026-11-02: source builds use fixed Development `0.0.0` for About, client headers and release-update comparison. Complete release metadata uses the CI-injected tag version and source commit; development builds make no claim to signed-release provenance. `tallyline --build-info` prints bounded public compiled metadata and exits before desktop startup, without needing resources or creating user state. Runtime environment variables cannot change this identity.

Tallyline saves the independent UEX environment choice for each game channel. Migration backs up the exact old settings before replacement and preserves release checks, saved notices and the optional Game.log witness. The mapping controls save before applying; changing the witness directory preserves these mappings.

If a local database already exists, settings migration backs it up consistently alongside the old settings in `data/backup`. A failed backup stops startup processing; it never falls back to a settings-only copy of an existing database.

Database schema 2 retains separate exact buy/sell commodity averages and known terminal container limits. Before an older database migrates, startup saves it together with the original settings. Old side-ambiguous averages are discarded; cached names and fetch times remain available. PTU never borrows LIVE averages.

Reference priors distinguish reported sell inventory from forecast demand and retain their source version and modification time. Each terminal has a separate 30-minute fetch lifetime; a failed refresh keeps its prior data. PTU has no LIVE prior defaults.

## Browsing cached reference data

Open **Reference data** to select LIVE, HOTFIX, PTU, EPTU or TECH-PREVIEW. The selected game channel uses its saved UEX mapping: LIVE and HOTFIX default to UEX LIVE; the other three default to UEX PTU. **Settings → UEX environment mapping** changes one channel at a time after a successful save. These choices do not enable the Game.log witness or read game files.

Search terminals by name, nickname, display name or location and commodities by name or code. Rows show the UEX ID to distinguish duplicate labels and codes. Selecting a terminal issues a background terminal-price request; selecting a commodity only changes the local selection. PTU browsing includes entries unavailable on LIVE. It never displays LIVE prices as PTU reference data.

The global status distinguishes **No reference data yet**, usable cached data and an offline cache. Each loaded catalogue endpoint shows **Age at last update**, the elapsed seconds from its last successful fetch to the worker's clock observation; missing endpoints show **Not loaded yet**. A reversed clock shows an unknown age rather than a fresh value. **Refresh reference data** queues a background refresh without clearing records, search, selection or keyboard focus. A failed refresh retains the last successful data and fetch times. Background results never switch pages, open dialogs or change the window state.

The browser loads the local SQLite cache before the first network response, then refreshes in the background through the primary UEX host. Reference requests need no credential. If the client cannot initialise or a request fails, cached records remain usable; an empty offline installation shows the explicit no-data state.

The bottom status area shows one line of **UEX staff guidance** for the selected reference channel. In **Manual Report**, choose the game environment to see the guidance for its mapped UEX environment. When you reopen a Draft, its environment determines the banner. Both views use at most 280 characters. Links and markup appear as plain text. You can still browse cached data and read the last available guidance offline or when submissions are paused.

A successful reference update clears a resolved reference-refresh delivery notice. It preserves an unrelated settings error until that settings operation succeeds. The reference page uses the same global status area without displaying a second copy.

A non-JSON reference response adds a **Last non-JSON reference response** line with its HTTP status, validated `cf-ray` if available, and observation time as UTC Unix milliseconds. This is the last incident, so it remains visible after a successful refresh; the separate cache status and endpoint ages describe the current reference data. It contains no HTML response, other response headers or credentials, and it does not change the selected page or browsing choices.

## Preview a screenshot folder

On the welcome screen or in **Settings**, find **Screenshot folder preview**. Enter the full path of a folder you want to inspect. Choose **Include subfolders** if needed. Leave **File extensions** blank for PNG, JPG, JPEG and BMP, or enter a list such as `png, jpg`. The preview also counts known HDR containers.

Leave **Only files newer than (UTC)** blank to count files modified in the last 24 hours. To set a cutoff, enter a UTC date and time such as `2026-01-31 14:30:00` or `31.01.2026 14:30:00`. A file modified at exactly that second is skipped.

Choose **Preview files**. Tallyline shows the estimated counts and the oldest skipped time in UTC. The modification time of a copy can differ from its capture time. Check any unreadable entries separately. The counts come before image validation and duplicate checks.

Under **Game channel for this preview**, keep **From path**, try a fixed channel or select **Ask for each image**. The path result stays visible. For example, HOTFIX normally maps to UEX LIVE. Your UEX mapping determines the preview when available. An unknown path with automatic selection would require a choice for each image. Changing the channel reuses the scan. Editing the folder path resets the choice to **From path**.

**Include older files in the estimate** updates the counts without a new scan. Observations over 24 hours old cannot be sent. Starting a new preview resets this choice. **Cancel preview** or change an input to discard the current scan. This preview reads metadata only. It does not import images, start a watcher or save the folder.

Choose **Add folder for this session** to keep those choices until Tallyline closes. Tallyline checks that the folder is still readable and points to the same location. A duplicate leaves the existing entry unchanged. If a folder moved or access changed, check the path and preview it again.

Under **Folders for this session**, use **Show path** to identify an entry. **Hide path** or leave the page to conceal it again. Disabling an entry keeps its position and choices. Removing it leaves your files untouched.

Choose **Edit filters for folder 1** or the corresponding button for another entry. Choose file extensions and whether to include subfolders. The same extension rules apply as in the preview. The list can contain up to 256 characters, including commas and spaces. To move the cutoff earlier or later, enter a UTC date and time in **New cutoff (UTC)**. Only files strictly newer than that time qualify. The current cutoff shows milliseconds when it falls between whole seconds. A blank field preserves an existing cutoff, including fractions of a second.

Select **Include files of any age** to remove the cutoff. Clear it and enter a time to set a new one. The 24-hour submission limit still applies. **Apply filters** changes all three options together for this session. **Cancel filter changes** or Escape in that editor discards the draft. Neither action scans the folder or changes the queue.

Expand **Game channel for folder 1** or the corresponding control for another folder. Select **From path**, a fixed channel or **Ask for each image**. The arrow keys move between options and select one. The folder shows the proposed UEX destination using your last confirmed mapping. You can change this choice even for a disabled folder. It lasts until you close Tallyline. Changing it leaves images already in the queue untouched.

Choose **Check folder** to check whether Tallyline can still open the same folder. This also works for disabled entries. If access fails, check the path and permissions, then try again. A missing folder stays in the list. Cancelling a check keeps the last result visible.

## Import screenshots on Windows

Under **Folders for this session**, choose **Import from folder 1** for a single enabled folder or **Import from all active folders** to scan the whole list. The scan uses the applied filters, cutoff and game channel for each folder. Check the displayed UEX destination before starting. The preview alone never starts an import.

Tallyline checks each file after it stops changing. It uses the file modification time for the cutoff. Check this time in the queue, especially for copied screenshots. If the time is wrong, correct it before review. Lowering the cutoff lets a later scan pick up older files. The same image under another name still counts as a duplicate.

You can cancel the import with the same button. Wait for the final counts before starting another scan. Already saved images stay in the queue. The list and queue show the actual numbers imported, skipped and outside the filter, with separate reasons for problems. If the scan could not start, check your saved channel mapping and local storage before trying again.

Before displaying the first new capture, Tallyline can check game versions with UEX. The request contains no image or file path. Import does not submit a report. Folder choices last only for this session. Imported records persist. Linux supports folder preview only.

When you reopen Tallyline offline, the queue restores the saved capture time, the channel decision and the LIVE and PTU versions observed during successful UEX checks. If a patch falls between two checks, review the version shown for that image. Opening the app offline leaves the last successful check time unchanged.

The queue shows how many files were already set aside at startup, grouped by reason. This includes interrupted image reads. Tallyline skips those files on automatic retries. The startup counts stay separate from the most recent scan and contain no file names.

The local register keeps the original absolute path for each file’s SHA-256 hash. Copies with the same content add no other paths. For each imported hash, the local queue records when the screenshot was taken, where that time came from and whether it is uncertain. It also records the game channel and its UEX environment. If the channel still needs to be selected, the queue keeps the reason. When the channel from the folder disagrees with the observed game channel, it keeps both.

Local database backups include these details. Keep the database and backups private because a path can include your username. The register and queue store no image data. An import notification identifies the screenshot only by its hash.

### Retry a file set aside on Windows

In **Queue and history**, choose **Review files set aside**. This reads the local register without opening screenshots. Check the reason and registration time. **Show original path** reveals the private path until you hide it, change files or leave the page. Use **Next file set aside** to move on. **Review files set aside** starts again with the first entry.

If needed, add the original folder again in Settings and check its file types, subfolders and time filter. Restore the original contents at the recorded path. Check the proposed UEX destination, then choose **Re-import file from folder 1** or the corresponding button for another matching folder. This tries just that file. You can cancel with the same button. The scan counts show the result. The figures under **At last startup** stay unchanged.

This action is for files that failed before an image entered the queue. An existing image or a file used by an active report cannot be imported again this way.

## Check pending game channels

The workspace shows how many imported images are still in the queue, including those restored after a restart. Choose the review button with the image count or open **Queue and history**. If saving removes the button you were using, keyboard focus moves to another image navigation button or the current page in the main menu. Once Tallyline has observed game versions, the count above the current image shows how many images still need a confirmed channel. Use **Next image awaiting a channel** to skip images with a confirmed channel. The search continues from the start after the last image. If the current image is the only one waiting, the button disappears.

Check the image number, capture time and UEX destination before choosing a game channel. If the folder and the running game disagree, both channels appear. Each choice applies to one image. Moving to another image leaves the choice unchanged. A confirmed image shows whether Tallyline used the folder path, a fixed folder setting or your choice for that image.

An image stays in the count while Tallyline saves your choice. If Tallyline cannot confirm the write, restart it to check the saved decision before trying again.

### Check an uncertain file time

Once the image is **Ready for recognition**, compare the suggested time with the original screenshot. Choose **Confirm the suggested capture time** to keep the exact time, including milliseconds. To correct it, choose **Enter an earlier time**, enter the earlier UTC date and time shown by your records and choose **Save earlier time**. Press Escape to cancel. Switching images clears an unsaved entry.

If the selected time is more than 24 hours old, Tallyline pauses before saving. Choose **Review the capture time** to check it again. Choose **Keep this time for local review only** if the time is correct. A draft containing that image cannot be released.

The queue replaces the uncertain suggestion with your decision. It keeps the channel and UEX environment and checks the game version at the confirmed instant. The image can then join a matching group. If the time is in the future, check your clock and try again. Confirming a capture time does not approve the age of a report.

If the queue changed before the write, Tallyline rejects the choice. Restart to reload the image. If Tallyline could not confirm a write, check the saved time after restarting before making another choice.

## Check a queued image

Open **Queue and history** and choose an image marked **Ready for recognition**. Confirm its time, game channel and UEX destination. Choose **Find terminal panels locally** to search the registered original for the shop and location field. The search runs only on request.

After a search, choose **Re-import image** to run the local panel search again. If the corner editor is open, close it first. This clears a comparison pinned to that image. The original time and destination stay with the same queue entry. The search does not create another image or save a report.

When a saved OCR draft uses the image, its source page shows **Re-import image** as unavailable and explains why. Review the saved fields and masked panels there.

- Choose **Review corners** to check suggested coordinates. The experimental layout can estimate one or both outlines. Check every corner against the original.
- Choose **Crop manually** if the image shows another screen, the terminal is too small, the headings do not identify both panels, or recognition is unavailable. You can also use this action when the layout is ambiguous.
- If the original is missing or has changed, restore the original contents at the first registered path and retry. A copy elsewhere cannot replace it. A linked parent folder can also prevent opening the original.

Start at [step 2 of the corner inspector](#inspect-terminal-corners). The queue supplies the image and its original UEX destination. You must still enter the private header boundary. **Check location locally** reads the corrected field on request.

On Windows AMD64, choose **Read shop locally** to check the corrected shop against the commodity list for the saved UEX destination. If that list is missing, refresh **Reference data** first. You can check the shop and location independently. While Tallyline reads either area, it keeps the preview on screen. Both reading buttons and **Preview both areas** become available again when the reading finishes.

Compare each suggestion with the screenshot. The preview shows the commodity, price in aUEC per SCU, quantity and available cargo sizes in SCU. Zero is a value. An uncertain field has no suggested value.

Select **Cargo sizes (SCU)** to inspect the strip of boxes on that card. Check the first and last numbers and every box between them. The preview suggests a sequence only if the numbers and box outlines agree. **Uncertain** means the sizes are still unknown. It never means the terminal offers no sizes.

Use **Tab** to move through a card’s commodity, price, quantity and cargo sizes. The outline shows the selected field in the masked shop. The detail view shows that part of the image. Press **Enter** or **Space** to move into the detail controls. Choose **Back to field** to return to the same value. When several readings compete, choose **View area** for the one you want to check. This only changes the view. The full shop image below always belongs to the current queue item.

Use **Enlarge detail** and **Reduce detail** to change the zoom. Move through a large detail with the direction buttons. If Tallyline cannot measure the digit height, adjust the zoom until you can read the field.

The preview may show cards with only uncertain readings. The experimental layout can miss cards, especially near the ends of the list. It needs a visible English section heading and two clear borders around each card. If the list is empty, check that the outline includes the tabs and the bottom of the shop.

### Check an uncertain commodity

Focus **Commodity · Uncertain commodity**. If the catalogue has possible matches, check the spelling and both lines of a wrapped name against the image. Use **Next commodity choices** and **Previous commodity choices** for more than eight matches. A single suggestion can still be uncertain.

Choose the UEX ID only if you can distinguish it. Otherwise leave the field undecided or choose **Exclude from comparison**. **Clear choice** restores the undecided field. Switching languages keeps your selection. Rechecking the image or successfully refreshing reference data discards the choice. If a refresh fails and the cached data stays the same, you keep your selection. No selection confirms a reading or changes a Draft.

Make choices on the current image before keeping it. While viewing the kept image’s detail, switch back to the current source to edit its choice. If another undecided row could represent the same UEX ID, Tallyline waits for you to resolve or exclude it before comparing that commodity.

Closing the form returns focus to the action that opened it. Changing images normally clears the preview. Neither viewing nor comparing suggestions changes a report or approves an attachment.

### Review one shop image

1. On the corrected image, choose **Check location locally** and **Read shop locally**. Select the terminal shown in the screenshot, even if there is only one suggestion. Check its UEX ID, the trade side and the capture time.
2. Choose **Preview this image’s readings**. If you have a shop pinned, choose **Clear comparison** first. Changing the comparison discards unsaved edits. If a name is uncertain, check the original and choose its UEX ID or **Exclude from comparison**. Request the preview again.
3. Check the image number and any gaps. Focus **Choose** to see a magnified detail. Use **Enter** or **Space** to select a price or stock quantity. Zero stock is a value. You can also enter a correction. **Hide this image’s readings** keeps your work for the same selection.
4. Choose **Save local draft** to keep the readings, your corrections and both masked areas on this device. If a nearby draft appears, [compare it with the image](#add-queued-images-to-a-saved-ocr-draft) or create a separate draft. Only the saved image leaves the queue. Open the draft on **Home** to review it. Nothing is sent to UEX.

### Compare two shop images

1. On a corrected image, use **Check location locally** and **Read shop locally**. Check the suggested names against the image. Use the UEX ID to distinguish terminals with the same name. Choose a terminal even if only one appears. With a clear trade side and a reliable capture time, choose **Keep shop for comparison**. Check the image number, time, terminal, side and destination shown with it.
2. Select another image and repeat both checks. Choose the same terminal ID. Use two different images from the same terminal, trade side, game channel and UEX destination, taken at most ten minutes apart. Both need reliable capture times.
3. Focus a field for a commodity that appears exactly once in each preview. Use **Enter** or **Space**, then **Tab** to reach the numbered source buttons. Choose one to see its reading and image detail. A difference leaves both readings unconfirmed. If the kept image lacks that field, its detail is unavailable.
4. Below the current shop, look for rows from the kept image without a unique match. Focus a field to inspect its original image and row number. To change a choice on that image, reopen it in the queue. Either preview may be incomplete.
5. Choose **Preview combined readings**. If a name is unclear, focus the commodity and choose its UEX ID or **Exclude from comparison**. You can exclude a row even if it has no suggested ID. Use **Clear choice** to reopen it.
   For **Ship Ammunition**, check the size on the second line of each card. Choose the matching UEX ID even when only one appears. If the size is cut off, exclude the card and capture it again. Choose the item without a size only when the complete card shows no size.
6. Match each page to its image number. Compare both prices and stock quantities with the original cards. A gap can hide cards whose heading is on the previous page. An item missing from the preview may still be on sale. The catalogue can also be out of date. Nothing is confirmed, saved to a Draft or sent.
7. Focus **Choose** for a price or stock quantity to see its highlighted source and a magnified detail. Press **Enter** or **Space** to use it. You can take the price from one image and stock from the other. **Clear selection** clears just that field. Repeated cards for one commodity within an image prevent selection.
   Check the first digit against the magnified price. The currency sign can look like an extra digit. If both readings remain possible, compare the sign and the first digit before entering the working price. If the stock field reads `O SCU`, check the image before entering zero. The letter alone cannot confirm the quantity.
8. You can also type a **Working price** above zero or a **Working stock** of zero or more. Press **Enter** or leave the field to apply a valid edit. Press **Escape** while editing to restore the previous value. The original readings stay visible.
   Check the source, age and difference below the field. **Your accepted report** identifies a local value. A **Commodity average** has no terminal age and uses twice the price tolerance. The comparison disappears while your edit differs from the applied value. If your channel now uses a different UEX environment, check the images again.
9. When values differ, the summary above the readings shows the number of major and minor deviations. Choose **Next deviation (F8)** or **Previous deviation (Shift+F8)**. Each jump focuses a working field and shows its original crop if you chose a reading. The last field leads back to the first. Finish an edit with Enter or cancel it with Escape before using these shortcuts. Moving the focus never confirms a value.
10. **Hide combined readings** keeps your work for the same comparison. Changing the image, terminal or commodity choice discards unsaved edits.
11. Choose **Save local draft** to keep both readings, your corrections and the masked shop and location panels on this device. Apply or cancel any unfinished edits first. After saving, the two images leave the queue. Open the draft on **Home** to check the saved fields and sources. Saving sends nothing to UEX.
12. If Tallyline lists nearby drafts, check their report numbers. You can [compare both images with one draft](#add-queued-images-to-a-saved-ocr-draft) and add them to it. Choose **Create a separate draft** to keep them unchanged or **Cancel** to return to the comparison. If a matching report changes, check the list again. A cancelled save can leave masked files under **Diagnostics**. Tallyline keeps these files and checks them before reuse.
13. Choose **Clear comparison** to forget the kept shop. Tallyline retains only one masked shop and its suggestions in memory for comparison. Reviewing the kept image’s corners again, rechecking it, successfully refreshing reference data or closing Tallyline also clears it. If the connection drops, you can still compare images and save your work locally. A change to the cached data, fetch times or local price history requires a new comparison even while offline.

The list under each terminal flags goods missing from the cached assortment for this trade side. Check the location field and the commodity names. The list can be out of date. With fewer than three clearly identified goods or too little current data, Tallyline cannot check the assortment. You can still choose a terminal for review. **Clear terminal choice** removes the selection for the current image. Neither action updates a Draft or sends data.

Include the whole scrollbar on the right of each shop. If a gap appears, use the image numbers to find the missing part of the list and capture it again. The numbers follow the queue, so the top of the list might be on image 2.

When a section heading has scrolled out of view, compare an adjoining image that shows the open section. Check the first cards against that heading. If the scroll position is unclear, the preview keeps those cards hidden. Clearing the comparison also hides them. Even when the scrollbar shows no gap, check for closed sections and cut-off cards. If Tallyline cannot tell whether you are buying or selling, include an open **In Stock** or **In Demand** section. **No Demand** alone cannot identify the trade side.

The reader can join **In** with **Stock** or **Demand** when both words line up with a single toggle on the right. If the toggle is unclear, include the full heading and its first card together in another capture.

**Only partly visible** means that neither image shows a whole card with that UEX ID. Capture the full card, including both borders. A cut-off card can flag a gap even when the scrollbar looks complete. Its price, quantity and cargo sizes stay out of the comparison. If a name is uncertain or appears twice in one image, check the source cards before comparing fields. Choosing a UEX ID, clearing the choice or excluding a row updates these hints.

## Game version updates

**Queue and history** shows a warning if a game version update is older than the saved one or contains different values for the same instant. Tallyline keeps the last saved versions. Check the system clock and choose **Refresh reference data**. The warning clears after a successful game version update. Opening the cached catalogue alone does not count as a new observation.

## Before taking a terminal screenshot

Open **YOUR INVENTORIES** and select the station before taking the screenshot. If the field still reads **SELECT LOCATION**, the image does not identify the station and buy cards can lack the cargo-size row. Select the terminal manually when reviewing such a capture. Leave missing container sizes unspecified.

## Screenshot formats

The shared decoder accepts SDR PNG, JPEG and BMP by their contents, even when a file extension is wrong. Sixteen-bit PNG samples retain their full precision through conversion to eight-bit sRGB. ICC colour profiles and supported PNG colour metadata are applied explicitly.

HDR PNG encoding and unsupported colour profiles receive **HDR or unsupported colour encoding – use an SDR copy**. JPEG XR, AVIF, HEIF and EXR originals are recognised but are not decoded or repeatedly retried. For a Game Bar JPEG XR original, use its SDR PNG copy when one is available; this does not claim that every capture tool creates such a copy. Other tools need an SDR PNG or JPEG capture. Capture-method recommendations still await the paired-capture checks in M2.

Files exceeding a hard size, metadata, pixel, profile or decoder-memory limit are set aside with a reason. Supported inputs above the 20 MP working budget are reduced with integer boxes, including edge pixels; the result records the original dimensions. Import controls and recognition are still being connected to this shared intake.

At startup Tallyline prepares the local OCR telemetry mitigation before opening storage or starting workers. It may relaunch the same executable once; no separate programme or launcher is required. On Windows a waiting bootstrap parent remains until the app closes and opens no helper console. Failed preparation stops startup before any OCR library can initialise. Native OCR loading and packaged telemetry checks are still in progress (R-NF-12).

## Manual commodity Drafts

The **Faction affinity (optional, -100 to 100)** field accepts only your own whole-number affinity with the faction running this terminal. Leave it empty when unknown: Tallyline never fills it from a screenshot, terminal or UEX reference. An entered **0** is sent as zero; an empty field is omitted. The value belongs to this Report and terminal, survives saving, restart, release and later selected-row copying, and applies only to commodity submissions. Choosing another terminal clears it; changing only side or environment keeps it. Affinity never relaxes price, stock or status deviation review. Invalid or unsaved input must be resolved before release.

The database schema 14 upgrade used settings schema 6 and required a coordinated backup. An older application refuses the newer database. See the [current settings upgrade](#settings-upgrade).

Open **Manual Report**. Under **Report details**, check the game environment and choose **Buy** or **Sell**. Select the terminal and choose **Create Draft**. When no terminal matches, change the name or location filter. You can correct the side and environment in the draft. Changing the game channel picks the published version for its mapped UEX environment. A missing PTU version leaves the version unknown and blocks release. Changing the side or terminal, or refreshing reference data, keeps the recorded version. Before sending, Tallyline checks the version and acceptance data separately. Each must be at most 15 minutes old. Missing data keeps the job on hold. A confirmed version change returns it to Draft for review. Check the reassessed values and confirm the channel, side and terminal ID again before release. On first use no environment or side is selected. The environment of the most recently edited manual Draft is offered on later starts. Terminal search covers names, nicknames, screen display names and location/system text, including fuzzy character sequences; the separate location filter narrows results. Previously used terminals appear first. Shared names still show each terminal and location separately; select the intended result explicitly.

Known terminal commodities already loaded when the Draft is created appear immediately as empty rows. Reference data loaded later offers **Add commodity** actions for the remaining rows. The global vocabulary search adds an unexpected commodity explicitly. Added rows start with empty price, SCU and status inputs. UEX values stay beside those inputs, with their age from the server modification timestamp. Each **Take over UEX values** button names its commodity by UEX ID. Focus the button and press **Enter** to copy the price, stock and status for that row. Typed and copied fields have USER origin. Tab or Enter commits a field. Escape restores the saved value of the focused field and keeps your other edits. Enter a status code listed for the current trade side. A zero SCU quantity is preserved as zero, while a traded price must be positive. Invalid input stays visible for correction. The message identifies the affected field and, for row entries, the commodity. If a reference refresh removes a saved code from the current side's list, the field shows the error and keeps the original value. A pending save disables further field edits; a failure keeps the input and shows an error. Clicking takeover, Add commodity or a context choice commits pending valid fields together with that action. Takeover deliberately replaces that row's uncommitted values; other rows keep their typed or invalid text. If any submitted edit is refused, none of that interaction is saved. Selecting another Draft while a save is pending does not transfer the request or let its result replace the newly selected Draft. If stored values changed while you were typing, reopen the Draft explicitly before editing that newer version; unfinished text is never silently rebased.

**Container sizes** are for comparison only. Manual reports omit them, even after **Take over UEX values**. You can continue without confirming sizes. For example, “8, 16, 24 SCU” lists three container capacities. The quantity in stock is a separate field. If your accepted report omitted sizes, the editor can still show the last UEX sizes. Check the source and age beside the list. An outdated reference is marked separately.

**Resume Draft** opens a saved Draft. Values are stored in the durable application database and available without credentials. Closing the application after a committed field preserves it for restart. Select another terminal, side or environment to change a Draft's context; user values are kept and references are selected again for that context. An environment change clears the old game-version assignment rather than silently relabelling the observation. The reviewed manual release controls below use the complete gate and durable queue; capture/OCR and older-capture version-history resolution remain in progress.

Corrected 2026-11-03 (durable queue): SQLite schema 9 supersedes the earlier schema-five description and stores manual Drafts, durable price/stock/status decisions and attachment metadata. Existing schemas 1–8 require the coordinated exact database/config backup before migration. New databases reach schema 9; older binaries refuse it. Migration preserves values, existing decisions, observation times, versions, recency, private crop digests and dated account screenshot requirements, without inventing price or stock approvals. The local Draft worker starts only after the startup coordinator completes and is joined before the writer lease ends. Native visual acceptance remains pending.

### Review prices and statuses

The top of a saved Draft shows price/stock/status counts for major differences, differences within tolerance, required confirmations and unreviewed decisions. The review section shows the exact entered price or SCU quantity, comparable reference, its age at review, signed unit difference and percentage. A missing prior is informational; a permitted commodity average is labelled separately and uses twice the effective price tolerance. An outdated reference suppresses minor colour marking but never lowers a major deviation or its confirmation requirement. USER values carry no invented reading confidence.

Press **F8** or **Shift+F8** to visit required decisions, or use the Previous/Next decision buttons. Focus clears only the durable unreviewed marker. Activate **Confirm price/stock/status for commodity**, cross-check the exact value and reference details in the dialog, then choose **Approve this exact value**. Use Page Up and Page Down to scroll long details while the value and actions stay visible. F8 leaves the open confirmation alone. The dialog opens with **Cancel** focused. Press Escape or activate **Cancel** to return to the same decision. Use Shift+Tab from **Cancel** to reach **Approve this exact value**. A change to the reference data closes the outdated dialog without approval. A currently loaded, privacy-confirmed private region from this Draft is shown at source scale with scrolling; use the attachment section's View action first if the saved private preview is not loaded. The review never loads an original screenshot.

When new reference data arrives, the editor waits for you to leave an active value field before reassessing the Draft. You can keep typing in the search fields during a refresh. Previously saved comparisons cannot authorise approval while the review updates. A new confirmation notice names the commodity and the affected price, stock or status. Press **F8** to visit the next decision. If the review fails, choose **Review latest saved values** to retry.

The price, stock and status fields identify the reference and approval state for the last saved comparison. Editing a value hides those descriptions until the comparison is current again. A reference stock of zero has no percentage difference. Status codes have no quantity or percentage difference.

If the selected side has no status codes, refresh the reference data or clear the optional status field. When the list is available, choose a code shown for that side. Refreshing the list keeps your input.

Each approval applies to the exact value, mapped UEX environment and deviation level before age adjustments. Changing the value or context clears approval. A worse deviation level revokes it, including when a tighter tolerance changes that level. Larger differences within the same Major level and the passage of time alone leave approval intact. Focusing a revoked decision leaves it open. Broader SCU validation remains open.

Recognition integration now has a fixed hash-bound Small baseline, private native-loading guards and complete upstream legal texts. A separate synthetic Windows diagnostic checks model output classes; the desktop does not yet perform recognition. Linux, the full pipeline and installation-profile acceptance remain in progress (R-OCR-1, R-SEC-7).

The separate headless OCR diagnostic now verifies below-normal worker priority before it runs. This is a developer diagnostic; desktop recognition and bounded OCR scheduling remain in progress; the developer reader provides explicit inactivity cleanup (R-NF-3).

A developer-only headless raw-reader checkpoint is now implemented with explicit per-model session reuse and idle cleanup. Its portable geometry/crop profile and raw-image/textline probe modes are described in [the example guide](../../crates/app/examples/README.md); it does not enable desktop screenshot recognition. Production scheduling, field interpretation, packaged Linux checks and installation-profile acceptance remain in progress (R-OCR-1, R-NF-3).

Developer-only typed Tiny/Small/Medium OCR research pairs now retain exact model/dictionary identities and private raw experiment receipts. They reuse the existing verified native runtime; production model selection, hardware evidence and complete delivery remain open (R-OCR-1, R-SEC-7; ADR-0012).

## Inspect terminal corners

To inspect a separate file, open **Manual Report** and choose **Inspect terminal corners**. You can inspect a file before creating a draft.

1. Enter the full path of a local screenshot at its original size. Use whole pixels without separators. The upper left is (0, 0). X increases to the right and Y increases downwards.
2. Enter a positive Y coordinate below the entire header, including the account balance. Tallyline blacks out the full width above and touching this line before straightening either area. Check the boundary yourself.
3. Mark the location field on the left, then the shop on the right. Enter each X and Y pair clockwise from the top left. Include the shop title and tabs. Keep the two outlines apart.
4. Choose **Preview both areas**. Check each region at source scale or 200%. Use Tab and Space to zoom and scroll. If either region is missing or private information is visible, correct the coordinates and try again.

5. To see suggestions in the report editor, choose a game channel. In either view, check the displayed UEX environment. You need a cached terminal list for that environment. Choose **Check location locally**. Compare each name and UEX ID with the screenshot. Even a single result is a suggestion. The report stays unchanged.

This optional step uses the packaged Windows AMD64 reader. If the reader is unavailable, you can still inspect the image and choose the terminal manually in the report editor. After repairing a missing or damaged installation, restart Tallyline before trying again. An unknown location can also mean the field shows a ship or the inventory prompt.

Editing any field clears both views and suggestions. Replacing the terminal catalogue clears outdated suggestions. Changing the channel or mapping in the manual editor also clears its suggestions. A queued image keeps its saved destination. **Discard pending preview** ignores the result even if the worker has started. **Close and clear previews** clears this form and returns to the action that opened it. The inspector saves and sends nothing. A location check cannot confirm an attachment. Use the separate attachment controls and review the exact image before releasing a draft.

## Private manual attachments

Scroll across and down to check every part of your selection. Even very wide or tall regions appear as a single image at source scale. If Tallyline cannot display all of it, the confirmation button stays hidden. Select a smaller region that still shows the required information and prepare it again.

Corrected 2026-11-02: the local attachment workflow accepts an explicitly selected file and a shop-panel rectangle in source pixels. Include the side tabs and needed location information, while excluding everything above the panels, especially the balance and personal data. Only the selected region is retained for the full-size preview; decoding and hashing run on a bounded below-normal worker. HDR input needs an SDR copy, unsupported colour metadata is refused, and a source reduced by the intake budget cannot reuse source-pixel coordinates.

The attachment editor component provides a local path input or file drop, **Prepare selected region**, a scrollable **100% source-scale preview**, and **Contains no balance or personal data**. Confirming this preview writes only the private crop to the application data directory, then commits its digest and privacy decision together against the current Draft version. A changed source or rectangle requires another confirmation. File modification time is uncertain: confirm the shown time or enter an earlier UTC Unix time. The display uses a readable UTC date; confirmation, replacement and removal never advance the Report observation time.

To tighten a selection, choose **Reduce this region**. Enter the number of pixels to remove from each edge. Use the scroll buttons to inspect the corners and **Enlarge preview to 200%** for small text. **Review smaller region** shows what will remain. Choose **Adjust edges** to revise it, **Cancel crop** to keep the previous region, or **Contains no balance or personal data** to save the region you see. Saving retains the observation time and does not send the report.

You can also reduce a saved region after deleting the original screenshot. Choose **View saved private region** first. If the private copy needs repair, check the entire original selection before restoring it. Then open the saved region again to trim it. A smaller selection cannot recover pixels outside its edges.

Editing a file path or a coordinate hides the previous preview. If a replacement fails, correct the selection or choose **Discard file selection** to keep the attachment on the draft. After a failed readiness check, use **Check attachment readiness** to retry.

**View saved private region** recovers the same source-scale pixels after restart, even if the original was moved or deleted. Missing or changed private files block attachment readiness and encoding. Select the source again, prepare its region and explicitly confirm the preview to repair the working copy. The original screenshot and its path are never stored in Report metadata. Removing an attachment does not delete retained Draft evidence automatically or refresh observation time.

Screenshot policy belongs to the currently validated account. A known requirement is shown with the date of its newest actual `screenshot_required` answer. **Try without screenshot** explicitly clears only this account's memory; unknown policy permits omitting an image, while a known requirement blocks that omission. `GET /user` supplies no requirement flag. A storage failure remains a visible block rather than becoming unknown policy. The submission queue commits actual screenshot-required answers before returning the Report to review; a dry-run test uses the same path.

Corrected 2026-11-03: SQLite schema 9 retains private-copy integrity and account-scoped dates introduced by schema 6, with a coordinated backup before migrating schemas 1–8. That upgrade used settings schema 6. Draft working copies under `manual-attachments/` in the durable data directory are never purged automatically. Installed Windows uses `%LOCALAPPDATA%/Tallyline/data`, Linux uses `$XDG_DATA_HOME/tallyline` (default `~/.local/share/tallyline`), and portable mode uses `<executable directory>/data/data`. Linux creates owner-only directories/files; Windows inherits the selected application data directory ACL. Crop files contain a bounded lossless ARGB region and source hash/rectangle metadata, never the original screen.

Open **Manual Report** and resume a Draft to use these controls, including offline reference state. The view uses the currently accepted credential account; another account never inherits its displayed requirement. Headless critical editor flows and real worker/storage restart paths are tested; no native visual acceptance is claimed. Attachment readiness checks do not complete the remaining Report release, observation-age, queue or sending rules; numeric review has its own gate.

## Test the UEX connection

Open **Help → Diagnostics**. To make one public request, choose **Test UEX connection**. UEX sees your IP address and Tallyline version. You do not need a UEX key. The check sends no credentials or game data. Wait for the result before trying again.

- An HTTP code means a response arrived. A refusal or redirect can still prevent access to UEX data.
- The API status and the number of buy and sell codes help you recognise a usable reply. Free text is hidden. For a non-JSON response, note the time and any Cloudflare Ray ID when asking for help.
- A timeout or connection failure means the check received no HTTP headers. Check your connection and system proxy settings before retrying. Tallyline uses the operating system's certificate trust and cannot tell which proxy route was taken.

The result stays in memory. Previewing and saving local diagnostics do not run the test or include the response.

## Check the size of masked OCR files

Open **Help → Diagnostics**. Under **Masked OCR files**, choose **Check file sizes**. The check runs locally on request without deleting files, exporting data or contacting UEX. The results are a snapshot. Starting a save hides earlier counts, even if the save stops before a draft is created. Once the save finishes, choose **Check file sizes** again for current totals.

The results show file counts and total bytes for **Open drafts** (pairs linked to an open OCR draft), **Unassigned** (pairs with no current draft) and **Temporary** (intermediate files from saving a pair). Each pair contains the masked location and shop from one capture. Manual `.crop` attachments are excluded.

If saving stops before a draft is recorded, Tallyline keeps the files. An older backup may still refer to them. On retry, Tallyline can reuse a complete pair only if every byte matches the newly prepared pair. It never uses temporary files as evidence.

**Missing files** shows how many expected pairs have no matching entry. **Unmeasured entries** shows how many recognised entries Tallyline could not measure safely. Totals use filenames and plausible file lengths only. The check does not verify image contents or show free disk space.

## Preview and save local diagnostics

Choose **Help → Diagnostics → Preview local diagnostics**. Wait for the app to finish loading settings and account state. The preview runs locally. It never tests a connection, loads an OCR model or writes a file.

- **build.txt** lists the build kind, app and compiler versions, compilation target, required ONNX Runtime version and, for a release, the source commit. The target describes the build. It cannot tell you the installed operating system version or which library has loaded.
- **settings.txt** lists the saved theme, interface language preference and zoom percentage. The value `system` means the app follows the operating system.

Use Tab to reach each read-only document. Review both before sharing anything. Files attached to public issues are visible to everyone. The app masks matching private values. It discards the preview if the account is refreshed or the display settings change. If a stored account is waiting for validation, check its status and request a new preview when it is ready.

To keep a [support export](../diagnostics-export.md), enter the full path to an existing private folder on this computer. Avoid shared, mapped or synchronised folders. Confirm that you understand who can read public issue attachments. Choose **Save diagnostics locally**. Tallyline writes just the two displayed texts to `tallyline-diagnostics.json`. It never uploads the file or replaces an existing one.

Wait for the result. If saving fails, a partial file may remain. Request a fresh preview and choose another private folder. Check the file yourself before attaching it to an issue.

## Distribution verification status

The packaging helper now writes plain archives from prebuilt directories and verifies approved tool bytes and harmless-fixture boundaries. See [the packaging record](../packaging-spike.md). These foundation commands do not establish a release, a complete application distribution or successful MSI/Debian installation. Windows OCR still requires the separately installed Visual C++ Redistributable described by ADR-0009; packages must not bundle the forbidden Microsoft runtime DLLs. Installed/upgrade/native-display and no-extra-prerequisite acceptance remain pending.


Prebuilt staging now includes the approved native OCR library, Small model/dictionary and original font licences, and checks their exact identities alongside the legal catalogue. A restored original font-licence encoding corrects a prior packaging mismatch. These byte-level checks still do not establish installed or native-display acceptance.

The distribution checks now reject a self-consistent legal catalogue that differs from the approved target inventory. Source evidence checks also reject changed source against a frozen archive. These preparation checks do not complete the protected package or installed-system acceptance gates.

## Guarded SCU review

Corrected 2026-11-02: **Manual Report → Price, stock and status review** now compares entered SCU quantities against the matching inventory reference. It shows the prior and its age, signed SCU and percentage differences, effective bands and the provisional policy source. A missing prior has no commodity-average substitute; a known zero is shown as zero, with percentage unavailable. Future timestamps have unknown age. **Reference outdated** lowers only a within-tolerance display; a Major deviation still requires confirmation. SELL status 1 never changes stock.

The provisional starting bands are **20 % and 16 SCU**. A quantity is Major only when it strictly exceeds both. **Settings → SCU review tolerance** accepts independent stricter values: whole percentage 0–20 and exact SCU minimum 0–16. **Save SCU tolerance** applies only after the save succeeds. Invalid or looser input shows an explanation and is not applied. Invalid stored choices independently fall back to their baseline with a visible error. [The evidence note](../scu-policy-calibration.md) explains the narrow real movement and synthetic sensitivity support; broader empirical validation remains open.

Counters include stock decisions. **F8** and **Shift+F8** visit required decisions; focus clears an unreviewed marker but does not approve a value. **Confirm stock for commodity** opens the explicit confirmation dialog with exact value/reference details and only a current confirmed private attachment preview when available. Approving records this quantity and context. A changed quantity/context clears approval; fresh references revoke it when the unlowered class worsens. Same-class magnitude changes or ageing alone preserve it. Background reviews never open dialogs or move keyboard focus, and typing delays them.

Corrected 2026-11-03: database schema 9 stores SCU decisions and settings schema 6 stores the two bands, after coordinated backups of older files. Legacy quantities receive no invented confirmation. Manual release/submission uses the durable queue; native visual acceptance remains in progress; [the implementation record](../scu-review.md) describes the numeric readiness boundary.

Distribution preparation now validates mapped source files in the actual source archive and seals the source reference before harmless fixture insertion. Stale legal source bindings fail the normal check. This remains preparatory evidence: complete protected installers, actual UEX token-format confirmation and installed/native acceptance are pending.

The preparation check now also rejects changed workspace manifests, including feature-only changes that leave the dependency lockfile unchanged. Installer and installed-system acceptance remain pending.

Packaging preparation now has fixed MSI/Debian assembly adapters, original component terms and source scopes in Debian metadata, and an independently inspected core CRT prerequisite probe. Prebuilt preparation also refuses mismatched compiled identity and executable bytes before inserting fixture data. These are development checks, not a completed release or installation result. Windows OCR still requires the separately installed Visual C++ Redistributable; final protected package and clean-OS/native acceptance remain pending.

Corrected 2026-11-02: Development installer/archive payloads rebuilt from a signed source revision have been independently unpacked and checked with harmless fixtures, preferred source and complete listed legal material. Portable archives written on Windows keep shared libraries as non-executable data; Debian retains its separate package permission profile. The Debian launcher omits an optional icon reference when no icon is supplied, and WiX uses actual file metadata without an unnecessary language fallback. See [the exact verification scope](../prebuilt-package-verification.md). No authenticated release, Windows OS isolation or installed/native acceptance is implied; the Windows runtime prerequisite remains.


## Release a reviewed manual Report

Corrected 2026-11-03: manual submission now uses the [durable queue](../submission-queue.md). After reviewing the selected Draft, choose **Release Report in shown mode**, or **Send test through queue** for dry-run mode. The test action is also available from onboarding. It creates no UEX report IDs or local price priors. The action waits for an actual reference refresh attempt before checking the exact Draft, account and current review decisions. Offline cache and the last validated account may remain usable for durable release. Sending waits for successful account validation in the current session; unavailable reference ownership blocks release.

If a row blocks release, look for its row number and commodity ID. Enter any missing price per SCU or stock in SCU and select a status. If the message asks for confirmation, check the existing value in review and confirm that field before trying again.

The global mode is always shown. **Settings → Submission** selects a mode for future releases and can tighten the observation-age limit from 60 minutes; the separate 24-hour hard limit remains fixed. Development builds and incomplete setup default to dry run; release builds after setup default to production unless overridden. Changing this setting or switching accounts never rewrites saved jobs. Starting a replacement credential candidate closes release and sending until current validation succeeds; offline revalidation of the remembered identity permits release while sending waits.

Choose **Queue and history** to inspect the fixed account/mode, outcome and current waits. Cancel only unsent work; Sending cannot be cancelled. After restart, unfinished unsent work returns to Draft for renewed release. An uncertain in-flight outcome remains unknown and is never sent again automatically. Account changes offer an inline keep/review choice without moving focus. Older-row and age confirmations retain the original values and observation time.

This checkpoint used database schema 9 and settings schema 6. Startup backs up the exact prior database/settings together before forward migration; older binaries refuse these schemas. Existing manual values, numeric decisions, attachments and account screenshot evidence are preserved. Native visual/provider acceptance and an explicitly approved real dry-run remain pending.

The source-level VLM transcription contract can parse recorded Markdown answers and explicitly retry a token-limited answer once. It is not connected to desktop recognition: no model is selected, no screenshot is sent and no report field is replaced by this contract (R-VLM-5, R-VLM-10).

The desktop uses approved IBM Plex Sans weights and explicit line heights for reference-browser headings, manual-review headings, required-decision text, action labels and existing widgets. Current exact price/SCU values use strong JetBrains Mono NL, confirmation values use large Mono, and reference/delta details use regular Mono. Prices and SCU comparisons use the [selected language’s separators](languages-and-accessibility.md#reading-and-entering-values). Differences retain their sign and precision. German percentages include a non-breaking space before the percent sign. Existing themes use small corners, strong field outlines and visible keyboard button focus. The shell composition is adopted; complete review-table composition and native display-scale acceptance remain in progress (R-UI-7, R-UI-10, R-UI-11, R-UI-17).

## State icons

Read the label beside the outline in the review. An octagon with an exclamation mark flags a major change. Check the value before confirming it. A database with a question mark means **No reference**. UEX has no previous value for this terminal, commodity and side. The [design preview](../design-system/README.md#explore-locally) also shows an eye with a question mark for checking a screenshot reading. Screenshot recognition remains in development.

Tallyline includes Tabler Icons 3.58.0 and its own crossed-out gamepad for a closed game. You need no extra icon font. See **Open-source licences** for the Tabler licence.

Manual price/SCU and stock-tolerance inputs use right-aligned JetBrains Mono values with muted aUEC/SCU, SCU or % suffixes. Their accessible names include the unit. Reference values stay beside empty manual inputs until explicitly taken over. Manual values still commit on leaving a field; tolerance settings still require **Save SCU tolerance**. Whole input groups wrap within narrow views. Native display-scale and text-size acceptance remains pending.

## Recover a held or paused submission

If UEX rejects a submission while you work on another page, the notice gives its number. Open **Queue and history** to check the error code. If UEX rejected the game version, make a new observation using a supported version. Dismissing a rejection notice leaves the queue entry unchanged. Previous rejections remain in the queue when you restart.

The queue shows the reason for a hold, the original account and mode, and any scheduled retry time. There are at most three automatic attempts in total. For temporary failures known to precede processing, delays start at 5 and 10 seconds. Each send has a 90-second timeout. An acceptance hold waits 15 minutes. A duplicate waits five minutes only if UEX identified the first row and there is no unresolved earlier send for the same key. Cancelling a job or returning it to Draft stops its timer.

If UEX may have stored any row, inspect the original attempt and resolve the rows before making a new Draft. A recent uncertain attempt may be linked for review. Older unresolved attempts still prevent an automatic duplicate retry. **Retry now** repeats the send checks and cannot replay a partial or uncertain request. An empty or damaged 404 response stays uncertain. A recognisable HTML 404 puts the queue on hold for an API change.

A key error first triggers a read-only account check. A passing check keeps the queue paused and offers Retry now; otherwise follow the shown re-authentication or availability action. App-token errors stop the whole queue; a version lockout requires a strictly newer stable app release, followed by explicit Retry now. Development builds, unknown originating versions and downgrades cannot clear it; startup never resumes it automatically. An API-changed hold requires an update or explicit retry. Fix a screenshot, time, row-limit or terminal refusal in the returned Draft and release it again. Rejected technical codes remain visible with an update/report recommendation; a rejected captured game version cannot be retried with the same version.

A receipt-check wait may represent already stored rows. It remains held across restart, cannot be cancelled or resubmitted, blocks older shared-row releases and performs read-only checks. Sending timeouts and HTTP 504 stay unknown, without automatic replay. Daily-quota exhaustion retains the affected token hold through cancellation and restart; the Daily app-token quota section below describes reset and recovery.

The database schema 10 upgrade used settings schema 6. Startup makes the coordinated database/settings backup before migrating older schemas, preserving original Report values, decisions, attachments and attempts. Native visual/provider checks and an explicitly approved real dry run remain open.

Account refusal and receipt uncertainty may be shown together. Retry now can acknowledge the queue pause while leaving the original uncertain or partially accepted Report closed to resending. Acknowledgement does not prove that UEX received or rejected its rows. The row-resolution and separate new-Draft controls below keep this original request closed to replay. The Daily app-token quota section below describes the token reset checks.

If UEX reports a key problem, the queue shows a pending account check. Wait for it to finish before using **Retry now**. If the check is unavailable, Tallyline can try it again after 15 minutes, even when the daily quota prevents receipt lookups. Each new refusal gets its own check. Checking the account leaves the queue paused and never resends your Report.

Corrected 2026-11-04: an unavailable read-only account check can later succeed or require re-authentication without making the saved queue unreadable after restart. Receipt checks and explicit queue acknowledgement retain their separate safeguards. A permanently rejected captured game version requires a new capture; the safe technical code remains visible.

## Resolve an unknown submission

An interrupted or uncertain send remains in the queue with its original attempt history. Expand **Inspect original attempt** to see the fixed target, side, game version, entered row values, actual attempted observation date and recorded times. **Check UEX evidence** performs a bounded read-only check for the original validated account. Verified IDs are shown with their returned dates; missing evidence leaves the outcome unresolved. A later duplicate response is evidence, not proof.

Choose **Mark received** only as your explicit statement: the Report becomes Submitted, while the original uncertain attempt and your decision remain visible. This creates no remote IDs or withdrawal permission. **Mark not received** retains OutcomeUnknown. It enables the separate **Duplicate as new Draft** action, which creates one new Report with the original observation time, game version and entered values. Review it fully, renew any attachment preview and working copy, and release it through the normal checks. The original cannot be resent or edited. Later positive evidence can still be attached to the original, including after duplication. If it proves received rows, the separate duplicate cannot be released or dispatched; inspect the original history. Cooldowns and independent queue holds remain in force.

The database schema 12 upgrade used settings schema 6 and required the coordinated backup. Withdrawal and general editable lifecycle retain their separate acceptance gates.

## Offline supplied panel inspection

The developer-only [supplied panel tool](../panel-preparation.md) accepts a reviewed independent geometry manifest and writes safe shop/location PNGs plus mapping evidence into a new private directory. It does not run OCR or update a Report, and manual/profile geometry still needs the separate full-size privacy confirmation before an upload. Text-size and tone results remain explicitly unavailable; output dimensions do not establish source resolution or legibility.

## Resolve a partially accepted submission

The expanded queue entry shows every original row. Open **Inspect original attempt** to view the fixed terminal, environment, side, game version, entered values and attempted observation date before making a decision. **Accepted** includes a verified UEX ID and returned date. **Received · your decision** is your dated statement and supplies no remote identity. A named failing row shows its technical code and typed reason; **Not stored** identifies a database failure. Rows after a named failure are **Not sent**. Rows before it remain unresolved until positive evidence or your explicit statement resolves them. Missing evidence never means not received.

Use **Check UEX evidence** with the original account validated. An initial incomplete successful response also starts one bounded positive check; neither action repeats the original POST. Each returned ID must match the terminal, commodity and exact original attempted date. A full 100-record window or absent match leaves the relevant row unresolved. For an unresolved row, choose **Mark row … received** or **Mark row … not received** only as your explicit statement. The original response, attempt count, values and dated decisions remain visible after later evidence and restart.

Resolve every row first. Tick one or more rows marked not received, rejected or not sent. Use **Space** to toggle a focused checkbox. The selection starts empty and clears whenever the submission changes. Choose **Copy selected rows to a new Draft** once. The queue lists the copied row numbers and the new Draft number. Open that Draft for review. It preserves the terminal, side, environment, observation time, game version and entered values. Review the copy fully and renew confirmations and attachment preview before normal release. Empty lines, withdrawn rows and rows marked accepted or unresolved stay out of the copy. A change to the reference price alone leaves the action available. Tallyline checks your original entries again when you copy them. If a receipt arrives later for a copied row, Tallyline blocks release and sending of that copy. A receipt for an excluded row leaves it available. The original is never editable or resendable.

Verified production rows become local accepted priors. An explicit statement creates no remote IDs, accepted priors or withdrawal permission. Row-specific provisional waits clear only for rows resolved not accepted; independent account, API, version, quota and duplicate waits remain. General withdrawal/correction retains its separate gate.

## Planned optional AI setup

Corrected 2026-11-04: optional AI remains planned work, with no engine or setup route selected. Tallyline prefers supplying the runtime and models. If custom integration becomes excessive, local Ollama and requested model downloads may be used; installation by the user is permitted only if bundled delivery cannot be implemented acceptably. This policy adds no current onboarding or Settings control.

AI will be off by default. If a local profile has passed security checks but its accuracy is still unproven, you must request each run and confirm each AI reading, including suggested corrections. Automatic and Always cannot start it. Unknown or changed files stay blocked even if you request a run.

Before any future model acquisition, the selected flow must explain the source/licence, bandwidth and permanent/temporary disk needs, metadata disclosed to the download source, progress, cancellation and supported resume. A first model download means AI is unavailable until verification completes and cannot work offline before then. Inference itself stays on this computer, without per-use inference fees. Missing or changed AI pauses AI with actionable Settings guidance; startup, manual entry and classic OCR remain available. Tallyline must use its own private child/configuration/model store and must never reuse or stop your existing Ollama service. The separate Windows OCR runtime prerequisite remains unresolved by this policy ([ADR-0013](../adr/0013-conditional-ollama-delivery.md)).

## Daily app-token quota

Corrected 2026-11-04: reports and authenticated receipt checks using an exhausted app token wait for its daily reset independently of the 30-minute production row budget. Everyone using the same built-in token shares that quota; changing accounts or secret keys does not clear it. Public reference refresh still works without the token.

The queue shows a UTC **Quota reset check** when the answer supplied a usable time. This is a check time: current account, observation age, game version, reference data, screenshot evidence, cooldowns and row budget must still pass before sending. If reset or trusted server time is unavailable, the token remains held. Ordinary Retry and cancelling a report cannot clear its quota. After the automatic attempt limit, cancel the held report for review and renewed release. To use another validated token for an already held report, cancel, review and release it again; that leaves the original token's independent hold intact. A failed local save of a known quota answer keeps reads for that token held until the exact answer is saved and its own reset is due. Receipt checks stop their remaining requests and concurrent submissions for the same token as soon as quota exhaustion is known, including before the check returns and while its evidence transfers to the queue owner.

Restart returns ordinary unfinished work to Draft for renewed release. A quota expiring after restart never resends that old job. Interrupted Sending stays an unknown outcome. The database schema 13 upgrade used settings schema 6 and required the coordinated backup.

Token associations remain protected across account changes. Session-only credentials do not gain durable token storage. Removing an account record is not the planned **Delete all local data** operation: that full wipe must also remove the Windows `Tallyline` / `uex-token-associations` entry, Linux Secret Service `application=Tallyline` / `record=uex-token-associations` item, or the explicitly selected `<data>/credentials/uex-token-associations` fallback, alongside `uex-credentials` and the other [documented locations](../plan/02-architecture.md#8-platform-integration). This unit adds no whole-data-wipe control.


A genuinely different explicit token can be validated independently when the intact protected store proves it differs from the held token. This comparison does not save an unvalidated token. A session-only choice keeps that proof in memory; missing or locked protected identity keeps a conservative hold.

## Skewed supplied-panel geometry

Corrected 2026-11-05: the offline supplied-panel tool follows the header's supporting bottom edge across the full width, preserving provably safe title pixels below it. Touching or numerically uncertain source cells are black before filtering; unsupported header labels are refused. Geometry and dumps use schema 2. Regenerate versioned source-bound schema-one sidecars and review their geometry and full-size crops; changing a version number does not confirm a proposal. Manual means explicitly supplied geometry, without owner-approval evidence. The existing full-size privacy confirmation before upload remains required. See [the panel contract](../panel-preparation.md).

## Send the other rows now

When a queued Report has both cooling rows and rows ready now, the queue shows both groups, each cooling row's UTC deadline and **Send the others now**. Reach the button with Tab and activate it with Enter or Space. This explicit action makes two released Reports; values, confirmations, observation age approval, screenshot evidence and optional faction affinity stay with their rows. The cooling part keeps the original Report identity. Blank, unsent manual placeholders stay unchanged with that part. If your session, the groups or a deadline changes, review the updated queue before choosing the action again.

The original job remains cancelled in history with its complete original snapshot. Each replacement has its own job and repeats all current account, reference, age, image, quota, row-budget and serial-send checks. A displayed deadline is not a promise to send. If state changes before the action is saved, refresh the queue and review the current result. A failed atomic save creates neither replacement and sends nothing. After an application restart, unfinished replacements return to Draft for renewed release.

Corrected 2026-11-06: the explicit mixed-cooldown split is implemented in source under database schema 15/configuration 6. Native visual and approved real-service acceptance remain separate; see [the source checkpoint](../submission-queue.md#explicit-mixed-cooldown-split-checkpoint---2026-11-06).


## When copying is unavailable

If a Report includes a screenshot, Tallyline checks its private image region before offering a copy. A missing or damaged region hides the copy action and clears any selected rows. If you have a backup, restore the exact private working copy. Tallyline checks again automatically. You may need to wait a minute if the file size and modification time stayed the same. Choose the rows again once the action returns.

Tallyline checks the region again when you activate the action. If that check fails, no Draft is created. Reports entered without an image can still be copied when their submission outcome allows it. A copy keeps the original observation time and needs fresh approval before sending.

## Copy a permanently refused Report

Corrected 2026-11-07: when a permanent refusal asks you to review a suspected client defect, **Duplicate as new Draft** creates one separate Report for correction and review. The original refusal and attempts stay in history with a link to the new Draft. Its observation time, captured game version, values and optional faction affinity stay the same. Review the new Draft and renew its approvals and screenshot preview/working copy before release. Copying does not resend the original.

A refusal requiring a new capture, including an invalid captured game version, has no copy action. Capture a new observation with a valid version instead. The database schema 16 upgrade used settings schema 6 and required the coordinated backup.

## Check a submitted row's lifecycle

Verified production rows show their latest saved UEX status, editability and check time in the queue. The seven statuses are Pending, Under review, Queued for live version, Approved, Consolidated, Declined and Expired. Missing or unverified rows have no invented status. Test submissions have no remote lifecycle.

Checks start five minutes after sending, repeat every five minutes for the first hour and every thirty minutes thereafter, and stop for a final status or after fourteen days. **Refresh lifecycle** checks the current account's eligible rows at most once a minute. The button waits while a read or local save retry is pending; an account change requires current validated credentials. Quota or unavailable service can delay a check. A saved Declined or Expired observation removes only that row's accepted local prior, while the original submission and acceptance history remain visible.

The remote window is limited to one hundred rows and has no documented pagination. If a row is missing, its last saved status stays visible. A missing row does not confirm removal. The [row withdrawal record](../submission-queue.md#row-withdrawal-backend) requires a [coordinated backup](#settings-upgrade) before upgrading an existing database.

## Withdraw a row at UEX

In the queue, find the production submission and check the row number and last UEX status. Sign in with the account that submitted it. **Withdraw row … at UEX** requests removal of that one row immediately. Only verified rows marked editable by UEX can be withdrawn. Consolidated rows are final. A test submission or a manual statement that UEX received a row cannot unlock this action.

Wait for the result next to the row. The original submission stays in your history. If a request was interrupted or UEX did not confirm removal, check the submission at UEX before choosing **Retry withdrawal**. Tallyline never repeats a removal automatically.

If the queue pauses, follow the message about your account, app token, Tallyline version or the UEX service. A rejected key requires you to validate the original account again. Once the check passes, choose **Resume the queue** to lift that hold. This allows queued submissions to continue. It leaves the failed withdrawal in the history and sends no new removal request.

## Settings upgrade

The current desktop uses database schema 28 and settings schema 9. Earlier version notes above describe individual upgrades. Tallyline backs up the old settings and any existing database together before upgrading. A client limited to database schema 27 cannot open schema 28. A client limited to settings schema 8 cannot read schema 9. Keep the matching pre-upgrade backup if you need to return to the older client. The full in-app restore process is still in development.

**Game version at import** in Settings lets you enter a whole number from 0 to 30 minutes. Choose **Save version limit** and check the saved value. The default is 30. A version check exactly that old still counts. With 0, only a check at the same instant counts. Saving changes the limit for future imports and leaves existing captures and the separate check before sending alone.

**Free disk space reserve** in Settings lets you choose 64, 128, 256 or 512 MiB to leave free after saving masked shop and location panels. The default is 64 MiB. Wait for any draft save to finish before changing the reserve. Changing it never removes files or allocates disk space. The app checks the reserve when it starts and after you save a different value. If space is low or cannot be measured, select **Check OCR storage** in the status bar to open the queue. You can also find the warning in the folder list. Choose **Check free space again** after freeing space or restoring access. If a write stopped, the check includes the size of that file. Choose **Save local draft** again once the warning clears.

Settings schema 7 saves `app.ui_language` as `system`, `en-GB` or `de-DE` and `app.ui_scale_percent` as a whole percentage. On upgrade from an earlier schema, the interface starts with **Follow system** and **100%**. Change either setting in the app.
