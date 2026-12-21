# Manual Report. An edit targeted an older version of the selected Draft.
feedback-draft_changed = Draft changed; reopen it before editing

# Manual Report. The repository rejected a value, the context or the stored Draft.
feedback-draft_invalid = Draft value, context or stored state is invalid

# Manual review. The price difference cannot be calculated exactly.
feedback-comparison_unavailable = Exact price comparison unavailable; cross-check the entered value and reference

# Manual Report. The editor cannot reach the local Draft store.
feedback-draft_unavailable = Draft storage is unavailable

# Desktop. A directory passed the write test but may expose local data to other users.
feedback-storage_permissions = Other users may have access to a Tallyline folder. Check the folder permissions.

# Desktop. The background service cannot open or use the local data store.
feedback-storage_unavailable = Tallyline cannot access local storage. Check folder permissions and available space, then restart Tallyline.

# Settings. A failed write leaves the previous choice active.
feedback-settings_save = Settings could not be saved. Check folder permissions and available space, then try again.

# Startup. SQLite requires its journal for recovery after an interrupted write.
feedback-rollback_required = A database write was interrupted. Keep the database and its journal together. Contact support for recovery. Import and sending are blocked.

# Desktop. Local settings or data are malformed or use an unsupported format.
feedback-storage_invalid = Tallyline cannot read the local settings or data. Check the file format and app version before trying again.

# Startup. $time is the localised UTC timestamp of the backup found in place of the active database.
feedback-restore_required = Backup from { $time }. Later changes may be missing. Your local copy is unchanged. Import and sending are blocked until review.

# Startup. The database requires a more recent application version.
feedback-newer_database = This database needs a newer version of Tallyline. Open it with the version that created it or later. Your local data is unchanged.

# Startup. $time is the localised UTC timestamp of the latest backup that passed read-only checks.
feedback-newer_database_with_backup = Open this database in a newer version of Tallyline. Latest checked backup from { $time }. Restoring it could erase later changes to history, withdrawal IDs, cooldowns, the queue and the file register.

# Startup. A failed backup check keeps imports and submissions blocked.
feedback-invalid_backup = Tallyline could not verify the backup. Check the original backup. Your local data is unchanged. Import and sending are blocked.
