# Settings. Page title for saved application preferences.
settings-title = Settings

# Settings. Heading for the colour theme selector.
settings-theme = Theme

# Settings. Heading for the combined text and control size setting.
settings-ui_scale_percent = Text and controls

# Settings. Explain the difference between the saved size and temporary keyboard zoom.
settings-scale_hint = Choose a size to use now and on restart. Ctrl + Plus and Ctrl + Minus adjust zoom temporarily.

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
