# UEX account setup. Heading shared by onboarding and Settings.
credentials-title = UEX account

# UEX account setup. Clarifies which local tasks work without an account.
credentials-local_use = You can browse and prepare drafts without an account. Credentials are required only to release reports.

# UEX account setup. Status before a valid key has been accepted.
credentials-unconfigured = No validated UEX secret key

# UEX account setup. Prefix before the identity returned by successful account validation.
credentials-validated = Validated account

# UEX account setup. The credentials will be available after restart.
credentials-durable = Credentials saved for future sessions

# UEX account setup. Temporary credentials must be entered again next time.
credentials-session = Session-only credentials: enter them again after restarting

# UEX account setup. Label for the masked personal UEX secret key.
credentials-key = UEX secret key

# UEX account setup. Distinguishes the personal secret from the game password and application token.
credentials-key_hint = Use your UEX secret key, not your RSI password or UEX app token.

# UEX account setup. Reveals only the key currently entered in the form.
credentials-show_key = Show key

# UEX account setup. Masks the key input again.
credentials-hide_key = Hide key

# UEX account setup. Reveals the user-entered application token.
credentials-show_token = Show token

# UEX account setup. Masks the application token input again.
credentials-hide_token = Hide token

# UEX account setup. Expands the optional application token override.
credentials-expert = Expert: use my own app token

# UEX account setup. Label for the masked personal replacement for the bundled application token.
credentials-token = Own UEX app token

# UEX account setup. Recovery when the built-in token is missing or unreadable.
credentials-token_missing = The built-in app token is missing or unreadable. Enter your own token or install a current Tallyline release.

# UEX account setup. Chooses temporary use without persistent storage.
credentials-session_choice = Keep credentials for this session only

# UEX account setup. Starts a read-only account and token check.
credentials-validate = Validate credentials

# UEX account setup. Busy status while waiting for UEX validation.
credentials-checking = Checking account and app token…

# UEX account setup. Input constraints apply to each credential individually. Preserve ASCII and the byte limit.
credentials-invalid_input = Enter a valid secret key and app token. Inputs must be printable ASCII and at most 1024 bytes each.

# UEX account setup. The personal key was refused. Direct the user to the profile.
credentials-invalid_key = UEX refused the secret key. Check the key in your UEX profile.

# UEX account setup. No submission permission. Avoid claiming an account ban.
credentials-not_allowed = This UEX account cannot submit DataRunner reports. Check your account status with UEX.

# UEX account setup. The application token was refused. Point to the expert override.
credentials-invalid_token = UEX refused the app token. Install a current Tallyline release or enter your own token using the expert option.

# UEX account setup. The application version must be updated before another check.
credentials-update = Update Tallyline before validating this account again.

# UEX account setup. A connection failure preserves the previously accepted identity.
credentials-unavailable = UEX could not be reached. Check your connection and try again. Your accepted account is unchanged.

# UEX account setup. Offers temporary use when persistent storage is unavailable.
credentials-storage_unavailable = The credential store is unavailable. Choose session-only credentials to continue without saving.

# UEX account setup. A locked store or denied access requires action outside the app or temporary use.
credentials-locked = The credential store is locked or access was declined. Unlock it yourself or choose session-only.

# UEX account setup. The stored record cannot be interpreted safely.
credentials-corrupt = The credential record is malformed or ambiguous. Check the secure store or choose session-only.

# UEX account setup. An uncertain write requires reconciliation before saving again.
credentials-uncertain = The store may have changed without confirming the result. Reconcile it before another save. Your accepted account is unchanged.

# UEX account setup. Failed persistence must not replace the previously accepted identity.
credentials-save_failed = Credentials could not be saved. Check the secure store or choose session-only. Your accepted account is unchanged.

# UEX account setup. Warns that the Linux fallback uses plaintext readable by other processes of the same user. Keep Secret Service as the service name.
credentials-fallback_warning = Warning: Secret Service is unavailable. The Linux fallback stores your key and own token as plaintext in an owner-only local file. Other programs running as you can read it. Use it only on a trusted device, or choose session-only instead.

# UEX account setup. Explicit acknowledgement of the plaintext fallback and consent to use the file.
credentials-fallback_confirm = I understand: use the protected local file
