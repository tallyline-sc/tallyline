# Settings. Page title for saved application preferences.
settings-title = Settings

# Settings. Heading for the colour theme selector.
settings-theme = Theme

# Settings. Heading for the combined text and control size setting.
settings-ui_scale_percent = Text and controls

# Settings. Explain the difference between the saved size and temporary keyboard zoom.
settings-scale_hint = Choose a size to use now and on restart. Ctrl + Plus and Ctrl + Minus adjust zoom temporarily.

# Settings. Minimum space to leave free after saving masked OCR files.
settings-panel_reserve = Free disk space reserve

# Settings. The reserve is a minimum, not a file-size limit.
settings-reserve_hint = Leave at least this much space free after saving masked shop and location crops. Open drafts keep their files.

# Settings. Heading for the age of a game version observation.
settings-version_title = Game version at import

# Settings. Applies once per import, independently of submission.
settings-version_hint = Check the game version again if the last successful check is older than this limit. With 0, only a check at the same instant counts. This setting leaves the report age limit unchanged.

# Settings. $number is the saved number of minutes, including zero.
settings-version_saved = Saved limit · { $number } min

# Settings. The editor adds the unit in minutes.
settings-version_age = Maximum age (0 to 30)

# Settings. Save the version freshness limit.
settings-version_save = Save version limit

# Settings. Shown when the number of minutes is invalid.
settings-version_invalid = Enter a whole number from 0 to 30.

# Settings. Selects the dark palette explicitly.
settings-dark = Dark

# Settings. Selects the light palette explicitly.
settings-light = Light

# Settings. Selects the high-contrast palette explicitly.
settings-high_contrast = High contrast

# Settings. Save failed because the settings worker cannot take requests.
settings-worker_unavailable = Settings could not be saved. The settings worker is unavailable.

# Settings. Uses the operating system theme instead of a fixed palette.
settings-system = Follow OS

# Settings. Heading for limits used when comparing cargo quantities.
settings-stock_title = SCU review tolerance

# Settings. Both thresholds must be exceeded. Existing quantities are never modified.
settings-stock_explanation = Both bands must be strictly exceeded for a major deviation. Changes apply on the next review without changing entered quantities.

# Settings. Label and permitted range for the relative quantity threshold.
settings-stock_percent = SCU percentage (0 to 20)

# Settings. Label and permitted range for the absolute quantity threshold.
settings-stock_minimum = Absolute SCU minimum (0 to 16)

# Settings. Applies the two stricter quantity thresholds together.
settings-stock_save = Save SCU tolerance

# Settings. Validation feedback for both limits. Only the percentage must be an integer.
settings-stock_invalid = Enter a whole percentage from 0 to 20 and an exact SCU minimum from 0 to 16. Looser or invalid values are not applied.

# Settings. Groups destination mode with the maximum age of observations.
settings-submission = Submission mode and observation age

# Settings. Distinguishes new releases of Reports from work already queued and explains build defaults.
settings-submission_explanation = Mode changes affect new releases only. Queued Reports keep their released account and mode. Development builds default to dry run; release builds default to production after setup.

# Settings. Uses the default chosen by the build and initial setup.
settings-mode_default = Use build and setup default

# Settings. Chooses a dry run for subsequently released Reports.
settings-mode_dry = Dry run for future releases

# Settings. Chooses live submission for subsequently released Reports.
settings-mode_production = Production for future releases

# Settings. The two configurable limits start at 60 minutes. The separate hard limit cannot be changed.
settings-age_explanation = The age limit and confirmation lifetime can only be tightened from 60 minutes. The separate 24-hour hard limit always applies.

# Settings. Introduces the effective observation-age limit.
settings-current_age = Current observation-age limit:

# Settings. Unit following a duration expressed in seconds.
settings-seconds = seconds

# Settings. Heading for the interface language selector.
settings-language = Language

# Settings. Uses the supported language preferred by the operating system.
settings-language_system = Follow system

# Settings. Explain that this preference does not switch the language of the game.
settings-language_hint = Choose the language for the interface. Game language stays unchanged.

# Settings. Fixed English endonym in the language picker. Show it unchanged in every language.
settings-language_english = English (UK)

# Settings. Fixed German endonym in the language picker. Show it unchanged in every language.
settings-language_german = Deutsch

# Settings recovery. $setting names the unreadable preference and $default gives the fallback value.
settings-invalid_value = The setting { $setting } could not be read. Using { $default }.

# Settings recovery. $setting names the field. $rejected and $default include their units.
settings-invalid_number = The value { $rejected } is invalid for “{ $setting }”. Using { $default }.

# Settings recovery. Name of the time limit applied to an observation and its confirmation.
settings-observation_age_limit = Observation-age limit

# Settings recovery. Generic fallback when there is no single numeric or named default.
settings-fallback = the default value

# Folder preview. Heading of the optional folder preview.
settings-folder_title = Screenshot folder preview

# Folder preview. Explain the scope and uncertainty of the estimate.
settings-folder_scope = Count files by modification time. Copies can have a different capture time. Nothing is imported or saved.

# Folder preview. Label for the full folder path.
settings-folder_directory = Screenshot folder

# Folder preview. The path is missing or invalid.
settings-folder_path = Enter the full path to a folder.

# Folder preview. Whether to inspect subdirectories.
settings-folder_recursive = Include subfolders

# Folder preview. Optional filter for the estimate.
settings-folder_types = File extensions

# Folder preview. Describe the default filter and the HDR rule.
settings-folder_hint = Leave blank for PNG, JPG, JPEG and BMP, or separate extensions with commas. HDR formats are always counted.

# Folder preview. Exclusive lower bound on modification time in UTC.
settings-folder_cutoff = Only files newer than (UTC)

# Folder preview. Show the calendar format and the default when this field is empty.
settings-folder_format = Use YYYY-MM-DD HH:MM:SS or leave blank for the last 24 hours.

# Folder preview. Reject invalid dates and times before requesting a scan.
settings-folder_date_error = Enter a valid UTC date and time, e.g. 2026-01-31 14:30:00.

# Folder preview. Help correct an invalid filter.
settings-folder_invalid = Enter extensions without dots or slashes, e.g. png, jpg.

# Folder preview. Inspect file metadata once.
settings-folder_start = Preview files

# Folder preview. Cancel the active request.
settings-folder_stop = Cancel preview

# Folder preview. Scan in progress.
settings-folder_waiting = Counting files…

# Folder preview. The scan result was discarded.
settings-folder_cancelled = Preview cancelled.

# Folder preview. The local worker could not take the request.
settings-folder_busy = Preview unavailable. Try again shortly.

# Folder preview. The selected folder could not be inspected.
settings-folder_unavailable = The folder is unavailable or its target changed. Check the path and access rights.

# Folder preview. The cutoff cannot be calculated.
settings-folder_clock = Check the system clock and try again.

# Folder preview. Only changes the displayed estimate.
settings-folder_older = Include older files in the estimate

# Folder preview. The submission age limit still applies.
settings-folder_age = You cannot submit observations more than 24 hours old.

# Folder preview. The original path did not identify a channel.
settings-folder_unknown = No game channel recognised in the path.

# Folder preview. $channel is the game channel recognised from the path.
settings-folder_channel = Game channel from path · { $channel }

# Folder preview. Accessible group for trying a channel policy without saving it.
settings-folder_policy = Game channel for this preview

# Folder preview. Use the channel recognised in the folder name.
settings-folder_automatic = From path

# Folder preview. Defer the channel choice until each image is reviewed.
settings-folder_ask = Ask for each image

# Folder preview. The current channel mapping cannot be read yet.
settings-folder_unmapped = UEX mapping unavailable.

# Folder preview. $channel is the game channel and $environment its proposed UEX destination.
settings-folder_target = Preview · { $channel } → { $environment }

# Folder preview. A channel would have to be chosen separately for each image.
settings-folder_pending = Choose a game channel for each image in the queue.

# Folder preview. $included counts eligible files and $skipped counts excluded files.
settings-folder_counts = Estimated files included { $included } · Skipped by date { $skipped }

# Folder preview. $time is the exclusive lower time bound in UTC.
settings-folder_bound = Cutoff { $time }

# Folder preview. $time is the oldest excluded capture in UTC.
settings-folder_oldest = Oldest skipped file · { $time }

# Folder preview. $time is the oldest excluded time in UTC and needs confirmation.
settings-folder_uncertain = Oldest skipped file · { $time } (unconfirmed)

# Folder preview. $links, $unavailable, $invalid and $changed are separate counts of omitted entries.
settings-folder_issues = Links { $links } · Unreadable { $unavailable } · Invalid times { $invalid } · Changed targets { $changed }

# Folder list. Live announcement for entry $number with its localised $status.
settings-folder_status = Folder { $number } · { $status }

# Folder list. The local settings worker is no longer available.
settings-folder_check_stopped = Folder check stopped · Restart Tallyline

# Folder list. Check access to entry $number once without reading files.
settings-folder_check = Check folder { $number }

# Folder list. Stop the check for entry $number.
settings-folder_cancel_check = Cancel check for folder { $number }

# Folder list. A check could open the selected target.
settings-folder_available = Folder accessible at last check

# Folder list. The selected directory was missing.
settings-folder_missing = Folder missing · Check the path

# Folder list. The system refused access to the selected directory.
settings-folder_denied = Access denied · Check folder permissions

# Folder list. The selected path points to another location.
settings-folder_redirected = Folder target changed · Review the path

# Folder list. The system could not verify directory access.
settings-folder_check_failed = Folder check failed · Try again

# Folder list. The worker could not take the check.
settings-folder_check_busy = Folder check unavailable · Try again shortly

# Folder list. Cancelled by the user.
settings-folder_check_cancelled = Folder check cancelled.

# Folder preview. Describe which choices the add action keeps.
settings-folder_keep_bound = This session will use your file filters, game channel choice and preview cutoff.

# Folder preview. Explain that including older files overrides the cutoff.
settings-folder_keep_all = This session will use your file filters and game channel choice for all capture times.

# Folder list. Reveal the path of entry $number on explicit request.
settings-folder_show = Show path for folder { $number }

# Folder list. Hide the path of entry $number.
settings-folder_hide = Hide path for folder { $number }

# Folder list. Label of the read-only path field for entry $number.
settings-folder_location = Path for folder { $number }

# Folder list. Confirm disabling the entry at position $number.
settings-folder_deactivated = Folder { $number } disabled.

# Folder list. Confirm enabling the entry at position $number.
settings-folder_activated = Folder { $number } enabled.

# Heading for the temporary list of screenshot folders.
settings-folder_list = Folders for this session

# Folder list. Session scope and limits.
settings-folder_temporary = This list clears when you close Tallyline. Import starts only when you request it.

# Folder list. Start a manual scan of all enabled session folders.
settings-folder_import_all = Import from all active folders

# Folder list. Start a manual scan of folder $number.
settings-folder_import = Import from folder { $number }

# Folder list. Stop the global scan after the current operation.
settings-folder_cancel_all = Cancel folder import

# Folder list. Stop the scan of folder $number.
settings-folder_cancel = Cancel import from folder { $number }

# Folder list. The global scan is running.
settings-folder_importing_all = Importing from active folders…

# Folder list. The scan of folder $number is running.
settings-folder_importing = Importing from folder { $number }…

# Folder list. Cancellation is pending.
settings-folder_cancelling = Stopping import. Images already imported will stay in the queue.

# Folder list. Explain local storage and the version check before import.
settings-folder_privacy = Import saves the original file path, hash and capture details locally, including in backups. Tallyline may check the game version with UEX. It sends no images or paths.

# Folder list. The worker refused the request before reading images.
settings-folder_not_started = Import could not start. Check the settings and try again.

# Folder list. The desktop has no file intake worker.
settings-folder_unavailable_import = Folder import is unavailable. You can still preview files.

# Folder list. The session has no confirmed folders.
settings-folder_empty = No folders added.

# Session folder. $channel is the selected game channel and $environment its proposed UEX destination.
settings-folder_destination = { $channel } → { $environment }

# Session folder. Open the filter editor for entry $number.
settings-folder_edit_filters = Edit filters for folder { $number }

# Session folder. Group of controls for entry $number.
settings-folder_filters = Filters for folder { $number }

# Session folder. Apply all changes to entry $number.
settings-folder_apply_filters = Apply filters for folder { $number }

# Session folder. Discard all changes to entry $number.
settings-folder_cancel_filters = Cancel filter changes for folder { $number }

# Session folder. Announce that entry $number was updated.
settings-folder_applied_filters = Filters applied to folder { $number }.

# Session folder. Exclusive lower time limit for the confirmed folder.
settings-folder_edit_date = New cutoff (UTC)

# Session folder. The blank value preserves the existing timestamp exactly.
settings-folder_edit_format = Use YYYY-MM-DD HH:MM:SS. Leave blank to keep the current cutoff.

# Session folder. The folder has no lower time limit yet.
settings-folder_require_date = Use YYYY-MM-DD HH:MM:SS to set a cutoff.

# Session folder. Clear the lower time limit for this folder.
settings-folder_any_age = Include files of any age

# Session folder. Limit on the whole extension list, including separators.
settings-folder_list_length = Limit the extension list to 256 characters, including commas and spaces.

# Session folder. One of the comma-separated items is empty.
settings-folder_list_empty = Remove extra commas or enter an extension in each position.

# Session folder. A control character is not valid in the list.
settings-folder_list_control = Remove control characters from the extension list.

# Session folder. Expand the channel options for entry $number.
settings-folder_edit_channel = Game channel for folder { $number }

# Folder list. $number is the one-based list position.
settings-folder_entry = Folder { $number }

# Folder list. Enable the folder at position $number.
settings-folder_enable = Enable folder { $number }

# Folder list. Disable the folder at position $number.
settings-folder_disable = Disable folder { $number }

# Folder list. Remove entry $number without changing any files.
settings-folder_remove = Remove folder { $number }

# Folder list. Status of an enabled entry.
settings-folder_enabled = Import enabled

# Folder list. Status of a disabled entry.
settings-folder_disabled = Import disabled

# Folder list. The app does not watch this folder.
settings-folder_manual = Automatic import off

# Folder list. The entry excludes subfolders.
settings-folder_direct = Top level only

# Folder list. The user explicitly included older files.
settings-folder_all_dates = All capture times

# Folder list. Removal affects only the session.
settings-folder_removed = Folder removed from the list. Files are unchanged.

# Folder preview. Keep the chosen settings until the app closes.
settings-folder_add = Add folder for this session

# Folder preview. Confirmation succeeded.
settings-folder_added = Folder added for this session.

# Folder preview. Rechecking access before adding the folder.
settings-folder_checking = Checking folder…

# Folder preview. The selected path or its target is already in use.
settings-folder_duplicate = This folder is already in the list.

# Folder list. The request no longer matches an existing entry.
settings-folder_changed = The folder list changed. Check your selection.

# Status bar. Opens the reserve warning in the queue.
settings-space_action = Check OCR storage

# Folders and queue. Free space falls short of the chosen reserve.
settings-space_low = Not enough space for OCR files. Free space on the data drive or change the reserve in Settings.

# Folders and queue. The local volume could not be checked.
settings-space_unknown = Free space could not be measured. Check access to the data drive.

# Folders and queue. Repeat the local reserve check.
settings-space_retry = Check free space again
