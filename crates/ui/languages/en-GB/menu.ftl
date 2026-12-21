# Desktop navigation. Opens product information and local diagnostics.
menu-help = Help

# Help menu item and heading of the local diagnostics page.
menu-diagnostics = Diagnostics

# Explains the two sections, including the distinction between required and loaded versions.
menu-diagnostics_scope = Review the build details, theme, language and zoom. The target and required ONNX Runtime version describe the build. This preview works offline.

# Explicitly request a fresh local preview without saving or uploading it.
menu-preview = Preview local diagnostics

# Polite status while the background worker masks the selected fields.
menu-preview_pending = Preparing the preview…

# Recovery after a local preview could not be prepared.
menu-preview_failed = The preview is unavailable. Try again after checking your settings.

# Privacy warning above the masked files. An issue attachment can be seen by everyone.
menu-attachment_warning = Files attached to a public issue are visible to everyone. Check both files before sharing. Neither file has been saved or sent.

# Label for the destination folder. Keep the output filename unchanged.
menu-export_directory = Existing local folder for tallyline-diagnostics.json

# The user must select a trusted, private destination.
menu-export_hint = Enter the full path to a private folder on this computer. Avoid shared, mapped or synced folders. Existing files are preserved.

# Explicit acknowledgement before the local save action.
menu-export_confirm = I understand that anyone can read files attached to a public issue.

# Save only the confirmed preview on this computer.
menu-export_save = Save diagnostics locally

# Announce the pending write without disclosing the path.
menu-export_saving = Saving the file…

# Confirm local storage without implying a transfer.
menu-export_saved = Saved tallyline-diagnostics.json in the selected folder. Tallyline has not published it.

# A failed attempt can leave a partial file. Another preview is required.
menu-export_failed = The file could not be saved in full. Preview the diagnostics again and choose another private folder.

# Heading for the local inventory of masked shop and location images.
menu-panel_title = Masked OCR files

# Explains the read-only scope of the file size check.
menu-panel_scope = Counts and sizes of local image pairs. This check reads draft records and file details. It skips image contents. It never deletes or exports files.

# Button to start one local inventory check.
menu-panel_check = Check file sizes

# Polite status while the background worker checks local files.
menu-panel_waiting = Checking local files…

# A save attempt invalidated the previous file counts.
menu-panel_stale = Files may have changed. Check the sizes again.

# Recovery advice when the inventory cannot be read.
menu-panel_failed = File sizes unavailable. Check access to local storage and try again.

# $missing counts absent draft files. $unavailable counts entries that could not be measured.
menu-panel_summary = Missing files · { $missing }. Unmeasured entries · { $unavailable }.

# $files counts distinct files for open drafts. $bytes gives their combined length in bytes.
menu-panel_open = Open drafts · { $files } / { $bytes } bytes

# $files counts pairs without a current draft. $bytes gives their combined length in bytes.
menu-panel_unassigned = Unassigned · { $files } / { $bytes } bytes

# $files counts unfinished writes. $bytes gives their combined length in bytes.
menu-panel_pending = Temporary · { $files } / { $bytes } bytes

# Heading above the public endpoint in Help → Diagnostics.
menu-connection_title = UEX connection

# Disclosure before the manual connection test. The destination appears separately.
menu-connection_disclosure = Each test sends one request. UEX sees your IP address and Tallyline version. No UEX key or app token is sent.

# Configured connection policy. The actual proxy route is unknown.
menu-connection_policy = Tallyline uses trusted certificates and proxy settings from the operating system. The actual route is unknown. Redirects are blocked and there is no fallback host.

# Button to request one public status check.
menu-connection_test = Test UEX connection

# Polite status while the connection test is outstanding.
menu-connection_pending = Testing the UEX connection…

# The local worker could not accept or finish this test.
menu-connection_unavailable = The connection test is unavailable. Try again later.

# The request deadline expired without a response.
menu-connection_timeout = No HTTP response arrived in time. Check your connection and try again.

# The transport failed before receiving a response.
menu-connection_failure = No HTTP response arrived. Check your network, proxy and trusted certificates.

# Substitute for a withheld API status in the connection result.
menu-connection_masked = withheld

# Substitute for a missing API status in the connection result.
menu-connection_missing = missing

# Successful test. $http and $status are the HTTP and API codes. $buy and $sell count distinct status levels.
menu-connection_levels = HTTP { $http } · API { $status }. UEX returned status levels for buying ({ $buy }) and selling ({ $sell }).

# UEX refused the check. $http is the HTTP code and $status is the safe API status.
menu-connection_rejected = HTTP { $http } · API { $status }. UEX refused the request. Try again later.

# Unusable reply. $http is the HTTP code and $status is the safe API status.
menu-connection_invalid = HTTP { $http } · API { $status }. The reply does not confirm valid status levels. Check the UEX service status.

# Non-JSON reply. $http is the HTTP code, $time the UTC observation time and $ray the safe cf-ray identifier or its absence.
menu-connection_non_json = HTTP { $http }. The reply was not JSON. When contacting UEX, include the time ({ $time }) and cf-ray ({ $ray }).

# The reply exceeded the size limit. $http is the HTTP code.
menu-connection_too_large = HTTP { $http }. The reply exceeded the size limit. Try again later.

# The reply could not be read in full. $http is the HTTP code.
menu-connection_interrupted = HTTP { $http }. Tallyline could not read the full reply. Check your connection and try again.

# Redirect blocked. $http is the HTTP code. The destination is withheld.
menu-connection_redirect = HTTP { $http }. Tallyline blocked a redirect. Check the UEX service status.

# Desktop navigation. Opens preferences for the desktop and account.
menu-settings = Settings

# Desktop navigation. Opens the product information and legal notices.
menu-about = About

# Desktop navigation. Returns to the workspace overview.
menu-home = Home

# Desktop navigation. Short sidebar label for pending and past submissions.
menu-queue = Queue and history

# Diagnostics. Published files can outlive an interrupted save.
menu-panel_retained = Files without a draft stay on this device. A retry can reuse a complete pair only after checking its contents.
