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

# Screenshot attachment. Open controls for removing pixels from a prepared or restored private preview.
attachment-trim = Reduce this region

# Screenshot attachment. Explain trimming within the visible parent without reading the original again.
attachment-trim_help = Enter how many pixels to remove from each edge. Keep at least one pixel in each direction. The saved region stays unchanged until you confirm the new preview.

# Screenshot attachment. Horizontal inset from the left edge in source pixels.
attachment-trim_left = Remove from left (px)

# Screenshot attachment. Vertical inset from the top edge in source pixels.
attachment-trim_top = Remove from top (px)

# Screenshot attachment. Horizontal inset from the right edge in source pixels.
attachment-trim_right = Remove from right (px)

# Screenshot attachment. Vertical inset from the bottom edge in source pixels.
attachment-trim_bottom = Remove from bottom (px)

# Screenshot attachment. Leave edit mode to inspect only the proposed crop. This is not a confirmation.
attachment-review_crop = Review smaller region

# Screenshot attachment. Return to editing the proposed insets without saving.
attachment-edit_crop = Adjust edges

# Screenshot attachment. Return to the previous preview without changing the saved attachment.
attachment-cancel_crop = Cancel crop

# Screenshot attachment. Explain why both release actions are unavailable.
attachment-crop_pending = Confirm the smaller region or cancel the crop before releasing this draft.

# Screenshot attachment. Explain the result of the next explicit privacy confirmation.
attachment-crop_review = Check all four edges. Confirming replaces the attachment with only the pixels shown here.

# Screenshot attachment. No edge has been reduced yet.
attachment-no_crop = Remove at least one pixel to review a smaller region.

# Screenshot attachment. The selected margins would leave an empty preview.
attachment-invalid_crop = Leave at least one pixel of width and height.

# Screenshot attachment. Discard local edits to the source selection without removing a saved attachment.
attachment-discard_source = Discard file selection

# Screenshot attachment. A previous attachment could otherwise be released while the user is changing the selection.
attachment-source_pending = Prepare the new region or discard your file selection before releasing the draft. The previous attachment is still on the draft.

# Screenshot attachment. Enlarge the private preview without interpolation.
attachment-zoom_in = Enlarge preview to 200%

# Screenshot attachment. Return to source scale.
attachment-zoom_out = Return to 100%

# Screenshot attachment. Explain the exact scale of the enlarged preview.
attachment-zoomed = Private preview at 200% · check the entire region

# Screenshot attachment. Move the viewport towards the left edge.
attachment-pan_left = Scroll image left

# Screenshot attachment. Move the viewport towards the right edge.
attachment-pan_right = Scroll image right

# Screenshot attachment. Move the viewport towards the top edge.
attachment-pan_up = Scroll image up

# Screenshot attachment. Move the viewport towards the bottom edge.
attachment-pan_down = Scroll image down

# Screenshot attachment. Explicitly approve the entire parent for restoring a missing copy.
attachment-repair = I have checked the full region for private data. Restore this copy.

# Terminal inspection. Opens a temporary correction tool outside the saved evidence.
attachment-open_panels = Inspect terminal corners

# Terminal inspection. Closes the local tool and forgets the file, coordinates and results.
attachment-close_panels = Close and clear previews

# Terminal inspection. Full path to an image chosen for temporary inspection.
attachment-panel_file = Local screenshot · full path

# Terminal inspection. Explains the coordinate system and the required panel boundaries.
attachment-panel_help = If Tallyline cannot find the terminal, enter the corners in pixels from the top left of your screenshot. X increases to the right and Y increases downwards. Include the shop title and tabs. On the left, select only the location field.

# Terminal inspection. The separate full-width mask must exclude all private header pixels.
attachment-header_help = Enter a Y value below the entire header and balance. Tallyline blacks out everything above and touching this line before straightening both areas.

# Terminal inspection. Last protected horizontal edge, in original pixels.
attachment-header_bottom = Bottom of private header · Y

# Terminal inspection. Group of shop-panel source coordinates.
attachment-panel_shop = Shop panel

# Terminal inspection. Group of location-field source coordinates.
attachment-panel_location = Location field

# Terminal inspection. Runs the bounded local image worker once.
attachment-inspect_panels = Preview both areas

# Terminal inspection. Pending state, announced without moving focus.
attachment-inspect_waiting = Preparing both previews locally…

# Terminal inspection. Separates a temporary local inspection from report evidence.
attachment-inspect_only = For inspection only. Nothing is saved, attached or sent. Close the previews to return to the report.

# Terminal inspection. Announces a completed local inspection.
attachment-inspect_ready = Both previews are ready. Check the header and both areas.

# Terminal inspection. Explains how to choose the reference environment.
attachment-location_context = Choose a game channel in the report editor to check the location.

# Terminal inspection. The mapped environment has no saved terminal list.
attachment-location_cache = Refresh the terminal list in Reference data before checking the location.

# Terminal inspection. Runs local OCR once without updating the report.
attachment-location_check = Check location locally

# Terminal inspection. Live status during local OCR.
attachment-location_waiting = Reading the location field locally…

# Terminal inspection. Introduces read-only terminal suggestions.
attachment-location_suggestions = Possible terminals. Check them against the image. Your report is unchanged.

# Terminal inspection. No usable candidate from the masked field.
attachment-location_unknown = No matching terminal found. Check the location area and channel.

# Terminal inspection. A bounded lookup was refused in full.
attachment-location_limit = Too many possible matches or too much text. Check the location manually.

# Terminal inspection. The local worker or its packaged reader is unavailable.
attachment-location_unavailable = Local reading is unavailable. Check the location manually.

# Terminal inspection. Accessible image name for the shop preview.
attachment-shop_alt = Straightened shop panel

# Terminal inspection. Accessible image name for the location preview.
attachment-location_alt = Straightened location field

# Terminal inspection. Recovery after invalid or overlapping outlines.
attachment-inspect_geometry = Check the image edges and the corner order. The location field must lie entirely to the left of the shop.

# Terminal inspection. Recovery when one selection has no usable samples.
attachment-inspect_masked = The header covers one of the selections. Choose visible areas below the balance.

# Terminal inspection. Bounded rectification refused the requested output or work.
attachment-inspect_limit = The selection is too large or distorted. Tighten the outlines and try again.

# Terminal inspection. Failed worker delivery or unavailable session ticket.
attachment-inspect_unavailable = The local worker is unavailable. Try again or reopen Tallyline.

# Terminal inspection. Explains why both release actions are on hold.
attachment-inspect_block = Close the corner inspection before releasing the draft. It does not replace the attachment.

# Terminal inspection. X coordinate in source pixels at the top left of the shop selection.
attachment-shop_tl_x = Shop top left · X

# Terminal inspection. Y coordinate in source pixels at the top left of the shop selection.
attachment-shop_tl_y = Shop top left · Y

# Terminal inspection. X coordinate in source pixels at the top right of the shop selection.
attachment-shop_tr_x = Shop top right · X

# Terminal inspection. Y coordinate in source pixels at the top right of the shop selection.
attachment-shop_tr_y = Shop top right · Y

# Terminal inspection. X coordinate in source pixels at the bottom right of the shop selection.
attachment-shop_br_x = Shop bottom right · X

# Terminal inspection. Y coordinate in source pixels at the bottom right of the shop selection.
attachment-shop_br_y = Shop bottom right · Y

# Terminal inspection. X coordinate in source pixels at the bottom left of the shop selection.
attachment-shop_bl_x = Shop bottom left · X

# Terminal inspection. Y coordinate in source pixels at the bottom left of the shop selection.
attachment-shop_bl_y = Shop bottom left · Y

# Terminal inspection. X coordinate in source pixels at the top left of the location selection.
attachment-location_tl_x = Location top left · X

# Terminal inspection. Y coordinate in source pixels at the top left of the location selection.
attachment-location_tl_y = Location top left · Y

# Terminal inspection. X coordinate in source pixels at the top right of the location selection.
attachment-location_tr_x = Location top right · X

# Terminal inspection. Y coordinate in source pixels at the top right of the location selection.
attachment-location_tr_y = Location top right · Y

# Terminal inspection. X coordinate in source pixels at the bottom right of the location selection.
attachment-location_br_x = Location bottom right · X

# Terminal inspection. Y coordinate in source pixels at the bottom right of the location selection.
attachment-location_br_y = Location bottom right · Y

# Terminal inspection. X coordinate in source pixels at the bottom left of the location selection.
attachment-location_bl_x = Location bottom left · X

# Terminal inspection. Y coordinate in source pixels at the bottom left of the location selection.
attachment-location_bl_y = Location bottom left · Y

# Terminal inspection. Ignore a pending reply without stopping the image worker.
attachment-ignore_panels = Discard pending preview

# Terminal inspection. The private header must have a positive height.
attachment-invalid_header = Enter a positive whole number of pixels with no separators.

# Terminal inspection. Each corner coordinate is a non-negative integer.
attachment-invalid_pixel = Enter zero or a positive whole number of pixels with no separators.

# Terminal inspection. The renderer cannot display the pair.
attachment-inspect_display = Both areas must be visible. The preview is unavailable on this device.
