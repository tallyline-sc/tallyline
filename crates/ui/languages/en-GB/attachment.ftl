# Screenshot attachment. Heading for the local image and privacy review controls.
attachment-title = Private screenshot attachment

# Screenshot attachment. Explains source coordinates, required exclusions and the local-only effect of saving.
attachment-instructions = Select a local screenshot and enter the shop-panel rectangle in source pixels. Exclude the terminal header, balance and personal data. Only an explicitly confirmed region is saved; nothing is submitted.

# Screenshot attachment. Names the file field and the alternative drop target.
attachment-source = Local screenshot path (or drop a file here)

# Screenshot attachment. Horizontal coordinate of the left edge in source pixels.
attachment-x = Left

# Screenshot attachment. Vertical coordinate of the top edge in source pixels.
attachment-y = Top

# Screenshot attachment. Horizontal size of the selected rectangle in source pixels.
attachment-width = Width

# Screenshot attachment. Vertical size of the selected rectangle in source pixels.
attachment-height = Height

# Screenshot attachment. Builds a preview without approving or sending it.
attachment-prepare = Prepare selected region

# Screenshot attachment. Opens the retained image region for inspection.
attachment-view = View saved private region

# Screenshot attachment. Detaches the image from the current Draft.
attachment-remove = Remove attachment

# Screenshot attachment. Explains how to examine the full region at original scale.
attachment-full_size = Full-size private preview · 100% source scale · scroll to inspect the entire region

# Screenshot attachment. Accessible description of the image preview. Do not expose its contents.
attachment-preview_alt = Selected private screenshot region at source scale

# Screenshot attachment. A display limit prevents privacy confirmation. Offer a smaller selection.
attachment-preview_unavailable = Tallyline cannot display this entire region at full size. Select a smaller region to review and confirm.

# Screenshot attachment. Explicit privacy confirmation for the displayed region only.
attachment-confirm_preview = Contains no balance or personal data

# Screenshot attachment. Introduces the time associated with the observation.
attachment-observed = Observation time:

# Screenshot attachment. Time entry in UTC seconds. Advancing the observation time is forbidden.
attachment-time_input = Confirmed observation time (UTC Unix seconds; earlier only)

# Screenshot attachment. Accepts the shown instant or an earlier value.
attachment-confirm_time = Confirm shown time or move earlier

# Screenshot attachment. Identifies the user as the source of the confirmed time.
attachment-time_user = Observation time explicitly confirmed by the user

# Screenshot attachment. The file timestamp alone is insufficient evidence.
attachment-time_uncertain = Imported file time is uncertain. Confirm the shown time or enter an earlier observation time.

# Screenshot attachment. Invalid or too-late timestamp. The Report time is the upper bound.
attachment-invalid_time = Enter a valid UTC Unix time no later than the Report observation time.

# Screenshot attachment. Prefix before the date when the requirement became known for this account.
attachment-required_since = Screenshot required since

# Screenshot attachment. Explicit action to proceed where omission is permitted.
attachment-try_without = Try without screenshot

# Screenshot attachment. An unknown requirement permits omission for manual Reports only.
attachment-policy_unknown = No screenshot requirement is known for the current account. A manual Report may omit its image.

# Screenshot attachment. Reading the policy failed. This differs from having no known requirement.
attachment-policy_unavailable = Screenshot policy could not be read. Retry the attachment check before release.

# Screenshot attachment. Checks the attachment prerequisites without releasing the Report.
attachment-check = Check attachment readiness

# Screenshot attachment. Passing the attachment check alone cannot release the Report.
attachment-ready = Attachment checks passed. Other Report release checks are still required.

# Screenshot attachment. A known requirement blocks release until a region is selected and approved.
attachment-required_missing = This account requires a screenshot. Select and confirm a private region.

# Screenshot attachment. Instruction before approving the precise preview.
attachment-preview_unconfirmed = Inspect the full-size region and confirm that it contains no balance or personal data.

# Screenshot attachment. Requires fresh selection and approval when retained evidence no longer matches.
attachment-missing_or_changed = The saved private region is missing or changed. Select the source again and confirm its full-size preview.

# Screenshot attachment. A concurrent edit invalidated the pending image operation.
attachment-conflict = The Draft changed while image work was pending. Reopen the current Draft and retry.

# Screenshot attachment. Rejects empty or out-of-bounds source coordinates.
attachment-invalid_region = Select a non-empty shop-panel rectangle within the source image.

# Screenshot attachment. Storage failure leaves the evidence unavailable for release.
attachment-storage_unavailable = The private attachment could not be saved. Check access and free space, then retry. Current evidence remains blocked.

# Screenshot attachment. The user must supply an SDR version before choosing a region.
attachment-hdr = HDR source: choose an SDR copy before selecting a region.

# Screenshot attachment. Lists the admitted image formats. Keep the acronyms unchanged.
attachment-unsupported = Unsupported image or colour metadata. Choose a supported SDR PNG, JPEG or BMP.

# Screenshot attachment. Source reduction changes coordinates. Do not carry the old crop across.
attachment-reduced = The image exceeds the source-scale intake budget. Choose a smaller source rather than reusing changed coordinates.

# Screenshot attachment. The selected image could not be decoded within the input limits.
attachment-source_unavailable = The source could not be read within the image limits. Check the selected local file.

# Screenshot attachment. The encoded screenshot exceeds the limit, so reduce the selected area.
attachment-encoding_limit = The private image exceeds the screenshot encoding limit. Select a smaller region.

# Screenshot attachment. Input safety limits were exceeded. A smaller source and colour profile may help.
attachment-input_limit = The image exceeds the header, pixel, colour-profile or memory limits. Choose a smaller SDR source with a bounded colour profile.
