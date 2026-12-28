# Languages and accessibility

> **Doc type:** User guide — current limits and planned workflows. Last reviewed: 2026-12-28.

## Choose the interface language

Open **Settings → Language**. In German, use **Einstellungen → Sprache**. The language options are at the top of Settings.

- **Follow system** (default) selects the first supported language in your system preferences at startup. If none matches, Tallyline uses British English.
- **English (UK)** selects British English.
- **Deutsch** selects German.

Tallyline remembers the choice after saving. To return to English, select **English (UK)** even when the menus are in German. Choosing a language leaves the game language and UEX destination unchanged.

If saving fails, the previous language stays active. Check folder permissions and available space. When you used the keyboard, the language option retains focus so you can press Space to try again. Tallyline waits for your choice.

### Reading and entering values

The same price appears as `1,234.56` in English and `1.234,56` in German. In a price or SCU field, leave out thousands separators. Enter `1234.56` in English or `1234,56` in German. If you switch languages during an edit, finish it with the decimal separator you started with.

In a manual Draft, press Escape to restore the saved price, quantity, status or faction affinity in the focused field. Tab checks the value as you leave the field. Read the message below the affected row or below faction affinity, correct the entry and press Tab again.

A queue timestamp such as `2026-12-12 14:30:00 UTC` appears as `12.12.2026 14:30:00 UTC` in German. The time stays in UTC. The Star Citizen Fan Kit notices stay in English.

**Current limits.** Both languages are bundled and work offline. Installing, editing and reloading additional packs in the app are planned. The app lacks the native screen-reader connection on Windows and Linux. Keyboard, scaling and screen-reader checks remain open on both systems.

## Adding a language

Export a translation template offline with the Tallyline executable. You need a text editor to translate the files. No compiler, account or translation service is required. In-app validation, installation, updates and removal are planned. A language pack changes the interface. It cannot change the game language, OCR anchors, UEX destinations or permission to send a Report.

Choose an existing, trusted local folder with no `en-GB` child. Use an absolute path without links. For example, in PowerShell on Windows run

```powershell
.\tallyline.exe --export-language-template "D:\Translations"
```

On Linux the equivalent command is `./tallyline --export-language-template "$HOME/Translations"`. The command exits without opening the desktop. On success it creates `en-GB` and prints nothing. Tallyline never replaces an existing folder. An interrupted export can leave incomplete files. Choose a fresh destination before retrying.

1. **Start from the template.** Keep the exported British English (`en-GB`) source, translator comments, manifest template and `GPL-3.0-or-later` licence text together. Copy the folder and name the copy with a BCP 47 language tag. For example, a regional `de-AT` pack can inherit `de-DE` and supply just the terms that differ.
2. **Describe your pack.** In `language.toml`, keep the template’s schema version, match the folder tag and give the language’s native and English names, pack version, fallback languages, number, date and time conventions, and optional licence information and credits. Avoid circular fallbacks. If a script needs another font, name a local system font or choose a supported font file for the pack.
3. **Translate by area.** Edit the UTF-8 Fluent Syntax 1.0 `.ftl` files. Keep message IDs and named variables intact. Translate each sentence as a whole, including plurals, controls, errors and accessible descriptions. Leave the Star Citizen Fan Kit unit and third-party notices untouched. Use invented examples without credentials, screenshots or personal data.
4. **Check the messages.** Run the [offline message check](#check-an-edited-template) on a complete working copy. Review punctuation, number conventions and accessible descriptions in context. The planned pack validator will also check the manifest, fallbacks and fonts. Right-to-left layout and editing still need testing.
5. **Install and try it.** Choose the local folder or ZIP. The app will check it before installing a user copy under `languages/<BCP47-tag>/` in your data folder. Keep the bundled files intact. Select the language, check its coverage before fallback, then try a long label and an unsaved decimal edit. Reload an edited pack without restarting. Updates use the same local checks and leave the previous copy in place on failure.
6. **Recover or remove.** Each missing message falls back through the bundled copy for that tag, declared parents and finally British English. Removing an override restores the underlying text. If a translation makes the interface hard to use, return to bundled English with user overrides disabled.
7. **Share only the pack.** Leave out settings, logs and other app data. For [contributions to Tallyline](../../CONTRIBUTING.md#translations), keep the `GPL-3.0-or-later` identifier and licence text for the translation. Include only approved redistributable font files with their own SPDX identifiers and licence texts.

### Check an edited template

Pass the absolute path of the folder **containing** the edited `.ftl` files. For a copy called `fr-FR` on Windows run

```powershell
.\tallyline.exe --check-language-template "D:\Translations\fr-FR"
```

On Linux run `./tallyline --check-language-template "$HOME/Translations/fr-FR"`. Use a trusted local folder and finish saving edits first. The command reads the messages, prints nothing on success and exits with status 0. It opens no window and leaves the folder and profile untouched.

An error such as `queue.ftl:437: variable mismatch` means that the message starting on that line uses different named variables from the English source. Compare it with the original, including every plural form. Correct the first reported problem and run the check again. For a missing message, look up the reported English ID in the source. The reported line is the last line of the edited file.

- Keep all 22 area files with their exact names. Only `LICENSE` and `language.toml` may sit alongside them. The command ignores their contents. Keep editor backups outside the copy you check. Links and extra entries fail the check.
- Use UTF-8. Each area can contain up to 64 KiB and the messages together up to 512 KiB. See [the input limits](../plan/02-architecture.md#template-message-check) for the line and nesting limits.
- Use plain text, named variables and selectors with one default at each level. Keep the product name, language names and protected About text unchanged. The two Fan Kit values can be omitted from their file or repeated exactly in English.
- This command checks complete message sets. It cannot certify a partial regional pack, a ZIP, the manifest, fonts, glyph coverage or layout. It never installs or activates the submitted translation.

## Accessibility

Open **Settings → Text and controls** to choose 80%, 100% (default), 125%, 150%, 175% or 200%. This resizes the whole interface. To increase contrast, choose **High contrast** under **Theme**. An explicit theme stays selected when the operating system changes appearance. **Follow OS** responds to light and dark theme changes. The desktop’s **High contrast** option uses dark surfaces. Try **Light high contrast** in the [offline design previews](../design-system/README.md#browser-previews). It is not yet a desktop setting.

Independent text scaling, full support for system text and motion preferences and configurable shortcuts remain open. See the [desktop guide](desktop.md) for temporary zoom and saved preferences.

The intended keyboard workflow uses Tab and Shift+Tab to move between controls and arrows within a group. Escape cancels the innermost edit or dialog. In review, F8 and Shift+F8 move between required decisions. Moving focus never confirms a reading or releases a Report. The planned structured alternative to images exposes the source, value and warning, with controls for inspecting or rejecting a reading without dragging.

The [release statement](../design-system/accessibility-report.md#release-statement-template) will identify which tasks were tested with Narrator or NVDA on Windows and Orca on Linux. An untested combination remains an open question. The [current report](../design-system/accessibility-report.md) records the available design evidence.

For assistance, [ask a question](../../CONTRIBUTING.md#asking-questions) or [report an accessibility barrier](../../CONTRIBUTING.md#reporting-bugs-misreads-and-ideas). Describe the task, app and OS versions, display settings, language, keyboard sequence and reader version if relevant. Explain what you expected and what was visible or announced. A short example with invented values is enough. Never post credentials or private capture data.
