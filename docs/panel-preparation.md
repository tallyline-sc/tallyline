# Supplied panel preparation

> **Doc type:** Living reference — implemented source slice; automatic locate and calibration open. Last reviewed: 2026-12-13.

The model-free `recognition::api::prepare_panels` application interface accepts an immutable decoded `ImageRaster`, supplied shop/location/header quadrilaterals and constructor-validated tightenable limits. It produces read-only upright safe working rasters bound to observable forward/inverse projective transforms, or a typed geometry, privacy-extent, output or sampling refusal. Required privacy confirmation is derived from the supplied-geometry result and cannot be disabled by a caller. It does not run OCR or locate a terminal automatically. Manual and profile geometry remain supplied evidence and require the separate full-size R-SUB-7 privacy confirmation before upload; this tool neither uploads nor supplies that confirmation.

## Anchor search windows

`recognition::api::model::AnchorPass::coarse` plans a whole-frame label search from the dimensions of the **decoded** image. Use the default 20 MP intake budget or a tighter one. A custom intake profile allowing more than 20 MP must still supply a raster within this limit. `AnchorSettings` defaults to 1080 rows, a 2048 px detector side and an 8 px retry threshold. These are internal starting values. The pass never enlarges a capture. It rounds the scaled width to the nearest pixel, breaking ties upwards and retaining at least one column.

`tiles()` visits the complete frame in row-major order. Each tiled axis overlaps by at least 30% of the pass height, rounded up. Windows share spare overlap across the seams and reach both edges. For a short side below 736 px the scheduler reduces the long **window** limit proportionally, so the detector's minimum size and stride of 32 still fit. It preserves the scale of the frame.

`AnchorTile::raster` builds one window at a time. Native windows copy exact rows. Reduced windows use the same integer area weights on both sides of a seam and round each channel to the nearest code, breaking ties upwards. `source_point` maps tile-local pixel edges through the actual frame width and height independently. Windows can include the private terminal header. Keep them transient on the local worker and discard them after locating labels. Only the separate masked panel path supplies crops for review.

`native_retry` takes the smallest measured cap height of SHOP INVENTORY or YOUR INVENTORIES in pass pixels. Missing inventory evidence or a height below 8 px calls for a native pass unless the first pass already used the decoded resolution. Invalid measurements fail explicitly. A label box height cannot stand in for the measured cap or decide price readability.

The planner refuses an impossible overlap, more than 64 windows or more than 128 million source-cell visits per pass before allocating any window pixels. It includes repeated filter visits across seams. For example, 1452×12960 would read 368,831,232 cells and fails with `TileLimit`. Each ARGB window uses at most 16 MiB. These limits cover window production. Detector tensors, model execution and peak process memory require separate measurement. The [synthetic tests](../crates/recognition/tests/anchor_search.rs) run without model inference or corpus downloads.

## Terminal labels

`recognition::api::find_text_anchors` takes the decoded frame, search settings and a local `TextDetector`. The Small reader detects regions once per window and passes each recognised line directly to the search. Only complete English labels match. The search ignores ASCII case and repeated spaces. It accepts `SHOP INVENTORY`, `YOUR INVENTORIES`, `COMMODITIES` and `AVAILABLE CARGO SIZE` with or without the trailing `(SCU)` on the cargo label. Extra words, digits, line breaks and lookalike characters invalidate a match.

The result exposes typed labels and clockwise corners in decoded coordinates. It retains no free text or pixels. The header label `COMMODITIES` helps locate the terminal. It cannot authorise a crop, clipboard admission, storage or upload. The reader overwrites the active input tensor before reusing its allocation, including on an initialisation error. This guarantee covers the worker's input buffer only.

A window may supply at most 1,000 lines. A pass may supply at most 4,096 lines. Each line may contain at most 4,096 UTF-8 bytes. Ignored text counts towards all three limits. A limit breach, invalid label geometry or a reader error discards the entire result, including provisional matches from a reduced pass.

The Small reader passes the original rectified crop alongside each recognised line. Literal inventory headings are measured on both reduced and native passes. Each pass has its own budget. The limit is 1,048,576 inventory crop pixels across all windows, including repeated observations at tile seams. Exceeding it invalidates the search. The crop is released after each line. There is no second rectification or model call for measurement.

[Inventory height](../crates/recognition/src/inventory_ink.rs) uses the midpoint of the fifth and 95th luma percentiles. The crop needs distinguishable foreground and background on either side of that midpoint. The background around the perimeter determines the polarity. Exact midpoint samples never extend a stroke. Blank columns separate letters. Each letter must form one eight-connected component of at most 16,384 foreground pixels. A majority of letters must also contain background within their bounds. The number of shapes must agree with the heading. At each letter centre, the top and bottom sample boundaries project back to the search window. The minimum projected height across all inventory headings controls the retry.

Missing or ambiguous ink, mismatched dimensions, clipped letters and rotated crops leave the height unknown. One unknown height or a height below the threshold triggers a full native pass. Its result replaces the reduced result. An already native search runs once. [Synthetic tests](../crates/recognition/tests/inventory_ink.rs) exercise both polarities, perspective, clipping and the shared limit. Corpus calibration remains open.

The [search tests](../crates/recognition/tests/anchor_labels.rs) use synthetic observations. The [reader tests](../crates/adapter-ocr/tests/reader.rs) exercise a failed load without running a model. Neither measures recognition quality or sets the price-digit readability threshold.

## Price clues

`AnchorEvidence::has_separate_prices` reports whether the final pass saw two spatially separate price tokens. Their amounts can be equal. An eligible token starts with the literal `¤`, contains a whole price with valid grouping and ends with the exact `/SCU` suffix. The existing field parser checks the number within its 128-byte limit. Digit repairs, missing slashes, alternative units and magnitude suffixes do not count during location.

Each price region maps back to the same decoded frame. A separating edge between two clockwise quadrilaterals proves that the observations are distinct, including on sloped lines. Touching or overlapping regions cannot establish a pair. The check holds at most 256 distinct unresolved quadrilaterals per pass. A further distinct region that leaves the overlap unresolved rejects the pass. After a match the reader still validates later observations and the line budget. The result carries one flag and no price text, amount or price coordinates.

The [synthetic cases](../crates/recognition/tests/terminal_structure.rs) cover window seams, repeated amounts, tilted rows, retry replacement, malformed late geometry and the overlap limit. This clue alone cannot admit a clipboard image.

## Cargo rows and recovery

The [cargo row search](../crates/recognition/src/cargo_row.rs) accepts individual literal sizes from the shared vocabulary of 1, 2, 4, 8, 16, 24 and 32 SCU. It looks for aligned outlines in decoded coordinates, including when the two readings come from different windows. The minimum starts at two neighbouring boxes. `AnchorSettings::with_minimum_cargo_boxes` accepts two through seven. A row may skip sizes for this clue. Contiguity remains an unverified assumption under A22. The search returns a flag without saving the digits, coordinates or image. It cannot supply a row's `container_sizes` or determine whether the user selected an inventory.

The [outline check](../crates/recognition/src/cargo_outline.rs) measures horizontal and vertical luma differences across the decoded image once, on the first size candidate. The two passes share only the contrast threshold. An edge needs a nonzero difference from both flanks of at least half the 90th percentile, rounded up. The search uses the reading's axes and probes radii from half to 1.25 times its height. At least three quarters of the samples across the central 87.5% of each edge must support the same bright or dark stroke. All four edges must agree. Each outline must contain its reading. Opposite radii, width and height, and neighbouring dimensions may differ by a factor of at most 1.5. Along both baselines require at least one projected pixel cell between outlines. Both the gap and the perpendicular offset are limited to half the smaller height.

The input limit of 20 million pixels bounds the gradient histogram to fewer than 40 million differences. Each pass allows one million additional pixel probes and up to 4,096 observations. A probe overrun or invalid candidate geometry discards the entire pass. [Synthetic tests](../crates/recognition/tests/cargo_row.rs) cover window seams, repeated readings, polarity, profile limits, clipping and failures. [Geometry tests](../crates/recognition/tests/cargo_row/geometry.rs) reject shared dividers, weak strokes on patterned backgrounds and isolated speckles. These parameters need calibration on the corpus. Grouped digits or a missed outline can still hide a row.

Call `AnchorEvidence::after_failed_location` only after a complete search and unsuccessful frame and profile fits. An English label yields `NotLocated`. A price pair or cargo row without English labels yields `LayoutLabelsNotRecognised`, the language hint for `NotLocated`. No evidence yields `WrongScreen`. A failed search yields no evidence object. This classification cannot admit clipboard content. The [automatic path](#automatic-clipboard-screening) discards all such misses. The manual recovery screen remains open.

## Shop frame candidates

`find_shop_frame` keeps the final observations from `find_text_anchors` and looks for four sides in the same decoded image. A failed native retry propagates the read error. Overlapping tiles may repeat SHOP INVENTORY. Every corner must agree with the lexicographically first observation within 10% of the smaller of its two vertical title heights. Missing or competing titles leave the corners absent.

`ShopProfile` supplies the title origin relative to the shop, its width and the shop dimensions in the same units. The title's horizontal span predicts the search rectangle. A positive fractional tolerance below one quarter sets each search radius relative to the corresponding dimension. The same tolerance limits relative aspect error and deviations in normalised title coordinates. Each side has a sampling budget of 4,096 positions along its length and a search radius of up to 512 cells. A request over either budget returns no candidate.

For each side, up to 32 evenly spaced perpendicular strips measure absolute differences between adjacent luma samples. The threshold is half the median strip peak, rounded up. Zero rejects the side. Each usable strip needs a peak at that threshold. Differences reaching half that threshold may form one continuous flank or two opposing flanks of a single stroke. Further reversals or separated peaks in the same direction invalidate that strip. Allow a stroke span of 1.5% of the shorter predicted side, rounded up to whole cells. The midpoint represents the stroke. Pairwise slopes over at least a quarter of the side and their median offset give the initial line. The least-squares fit needs at least three quarters of the requested probes within 0.75% of the shorter side plus half a sample for raster rounding, including support in both outer eighths. A second check at one-pixel intervals requires a matching gradient along at least three quarters of the predicted length. Isolated marks at the strip positions cannot establish a frame.

The four sides use at most 2,195,712 luma reads after the anchor search. Scratch storage per side includes up to 32 strips of 1,026 samples and 496 slopes. The fit borrows the raster. The intersections must form an upright convex quad within it. The inverse projection must place all four title corners inside the frame in a single wide line near the expected position.

`ShopSearch::corners` returns the candidate clockwise from the upper left in decoded pixel-edge coordinates. The result grants no crop, clipboard or upload permission. The synthetic checks cover skew, both polarities, doubled scale, one-pixel strokes, weak noise, distractors, clipped and missing sides, conflicting labels and native retries. Profile calibration and visual acceptance on real captures remain open.

## Selector and profile preview

`find_terminal_frames` takes one `TerminalProfile` for the expected layout. It uses the same final search and source raster for both sides. `LocationProfile` gives the horizontal inset and the rise of the YOUR INVENTORIES title's top left from the field's top left, the title width and field dimensions in common units. The title must be entirely above the field. Its left edge may line up with the field. The first selector can hold a placeholder or an inventory other than the current terminal. Its geometry provides no location name.

For both frames, horizontal search strips follow the title slope. The measured upper and lower lines determine where to look for the sides. The selector must be left of the shop frame, or left of every observed shop title when the frame is absent. A missing or ambiguous selector leaves a measured shop intact. Two four-sided fits use at most 4,391,424 luma reads after the final search. Both share the same per-side storage limit.

`TerminalSearch::shop` and `location` expose measurements only. If either measurement is missing, `profile_preview` can offer a separate pair. Each missing frame needs a unique title, a plausible projection inside the raster and agreement with the other column. The shop estimate starts on the sloping top edge of SHOP INVENTORY. The profile aspect check applies again after cutting off the upper margin. A measured counterpart stays unchanged. `EstimatedPanels` identifies which of the two extents came from profiles. Without a plausible pair the UI still needs manual recovery.

`ProfilePreview::prepare` borrows the original capture. The caller supplies independent header geometry, target dimensions and preparation limits. The existing pre-filter mask applies to both panels and a refusal yields neither crop. Every resulting pair carries profile provenance and requires full-size privacy confirmation. Preparing the pair never makes a release decision.

## Matching terminal layouts

[`match_terminal_profiles`](../crates/recognition/src/profile_match.rs) accepts one to eight supplied `TerminalProfile` entries. An empty or oversized list fails before the detector runs. The cap bounds frame fitting at 35,131,392 luma reads after the final anchor pass. The detector covers the image once at the search scale and retries at native resolution only under the usual heading rules. An incomplete pass fails the whole search. Fitting each layout borrows the same decoded image and final heading evidence.

A layout needs both the shop and the upper inventory selector. A unique measured pair takes precedence over any projections. If no pair is fully measured, only one plausible projected pair can be offered for review. Competing pairs at the strongest level leave the choice open, including repeated entries. The search never combines panels from different layouts. With no plausible pair, the final observations distinguish a missing frame, unrecognised layout labels and a wrong screen.

`ProfileMatch::measured` exposes only a unique fully measured layout. `for_review` also permits a unique projected pair, with the estimated panels identified by `profile_preview`. Both retain the chosen layout for working scale, header masking and full-size confirmation. They grant no clipboard, storage or upload permission. Colour does not identify a terminal or a star system.

The [synthetic cases](../crates/recognition/tests/terminal_frames/profiles.rs) vary the panel width, foreground colour and candidate order. The [Pyro Gateway JPEG](../tools/ocr-eval/tests/terminal_frames.rs) checks the projected fallback with supplied headings. The tests do not establish detector recall or calibrate release profiles.

## Automatic clipboard screening

[`screen_clipboard_image`](../crates/recognition/src/clipboard_screening.rs) takes ownership of a decoded raster. It uses supplied settings, a borrowed detector and one to eight layouts. The [anchor search](#anchor-search-windows) limit of 20,000,000 pixels applies before reading alpha. A single non-opaque pixel rejects the image before detection. Transparent pixels can hide terminal colours.

The final pass must yield one fully measured shop and selector pair under the same profile. The `COMMODITIES` heading must share a nonempty horizontal interval across its full height with the left inventory title and clear the [heading exclusion check](#heading-based-privacy-preview). Repeated identical boxes count once. Distinct boxes for the same heading rule out automatic intake. A projected frame can still be reviewed after explicit import. Prices or cargo boxes alone cannot identify a terminal. The selected inventory, including `SELECT LOCATION`, does not affect screening.

Success returns the original raster for ordinary admission. A miss, a detector failure or a budget violation drops it and returns only `None`. No error details or partial observations leave the function. The caller may increment a count. Screening grants no permission to persist a working copy or send an image.

[Tests](../crates/recognition/tests/terminal_frames/screening.rs) use synthetic pixels and supplied readings. Clipboard access, bounded decoding, cancellation, queue pressure, retention and acceptance on real detector output remain open. No operating system monitoring is active.

## Heading-based privacy preview

`TerminalSearch::prepare_preview` uses only the capture that produced the final observations. It takes the measured frames if both are available. Otherwise it requires a complete profile proposal and records which frames were estimated. Both paths require full-size privacy confirmation. The caller can supply dimensions directly or derive them from the final headings. Both routes use the same preparation limits.

The line from the lower left of YOUR INVENTORIES to the lower right of SHOP INVENTORY sets the full-width exclusion boundary. It deliberately covers parts of both headings. It never uses the balance text. Its depth must strictly exceed each corresponding title's upper edge across the width of the crop, including the two outer bilinear support cells. It must also cover the shop frame's upper edge. Each comparison at the two ends of the interval uses outward-rounded cross products. The difference between the two lines is linear, so its minimum occurs at an endpoint. Every selector corner must lie strictly below the boundary.

Each title needs a single agreed box. Near-duplicate positions can support frame measurement but block this preview. Any COMMODITIES observation must lie entirely above both the line joining the outer upper corners and the exclusion line. Where its horizontal extent overlaps a title, all its corners must also lie strictly above that title's upper edge. Uncertain comparisons and conflicting positions refuse both outputs. The same source-cell mask runs before bilinear or area filtering.

The [synthetic cases](../crates/recognition/tests/terminal_frames/header.rs) check contact, repeated detections, conflicting slopes and both filters. The [Pyro Gateway test](../tools/ocr-eval/tests/terminal_frames.rs) uses a public JPEG with supplied headings. It compares the source mapping and selector pixels against preparation with a separately supplied header. Neither test runs a model. Incorrect labels, a shifted game layout or unrelated overlays can still require manual redaction. These results grant no permission to store or send either crop.

## Working scale from inventory headings

[Working scale](../crates/recognition/src/working_scale.rs) uses the final search and its own image. For each inventory heading, the reader measures the shortest letter in two coordinate systems. The window height determines whether to retry. The decoded height determines the estimated size of the field text. Each glyph's horizontal and vertical displacement is scaled separately before computing its length because the reduced frame width is rounded. A supplied vertical measurement uses the vertical scale. A native retry replaces all previous measurements.

`TextRatios` requires two finite positive ratios from the layout profile. These relate the price digits to SHOP INVENTORY and the location letters to YOUR INVENTORIES. No theme is selected implicitly. Both headings need measured ink and consistent repeat observations, including the heights. A missing measurement or an ambiguous repeat leaves the scale unknown. A caller can still request explicit dimensions subject to the same geometry and masking checks. A detector box cannot stand in for ink.

`TerminalSearch::working_scale` uses each actual preview quadrilateral, measured or estimated. The vertical derivative of its projective map at the heading centre gives the local decoded pixels per unit panel height. Divide by the estimated field height and multiply by the 22 px working target. The width follows the profile aspect, accounting for the trimmed upper margin of an estimated shop. Round each side to the nearest pixel with half pixels rounded upwards. Reject zero, non-finite and oversized dimensions before sampling. The [scale tests](../crates/recognition/tests/terminal_frames/scale.rs) exercise perspective, mixed origins and shared limits.

These are estimates for layout only. `WorkingScale::prepare_preview` preserves the source transforms and the requirement for privacy confirmation. The [field assessments](#card-completeness-and-text-size) accept supplied, measured and estimated panels directly. Only the independent field measurements decide legibility. The ratios in the tests are synthetic. Release calibration and assignment of text ratios to the selected geometry remain open.

## Coordinates, filtering and privacy

Coordinates describe the raster actually decoded, including any intake reduction. Corners are clockwise top-left, top-right, bottom-right and bottom-left in raster-edge coordinates; the full raster has edges `(0,0)` through `(width,height)`. Output pixel centres are half-integers. The returned transforms map output-edge coordinates to source-edge coordinates and back. Tall panels remain upright. Working dimensions describe layout pixels, never physical resolution, source glyph height or improved recognition detail.

Corrected 2026-11-05: the supplied header describes the complete terminal header/balance envelope independently of balance text; it may start below the raster top. Its supporting bottom edge BL→BR defines `F(x,y) = dx*(y-BLy) - dy*(x-BLx)`, with `F <= 0` prohibited across the entire raster width, including outside the header's X extent. The header must be finite, in-raster, convex and clockwise TL/TR/BR/BL, with provable `TL.x < TR.x`, `BL.x < BR.x`, `TL.y < BL.y`, `TR.y < BR.y` and both top corners above the supporting edge. Unsupported, reversed, vertical or numerically ambiguous orientation is a Geometry refusal, without reordering or fallback. Mathematical validity cannot establish the actual terminal layout or detect every semantically incorrect annotation.

A source cell is the closed rectangle `[x,x+1] × [y,y+1]`. Because `dx > 0`, either top corner touching, entering or uncertainly meeting the prohibited half-plane makes the whole cell opaque black **before** filtering. Both top corners must be provably below to retain it. This includes bilinear neighbours outside the nominal crop and every area-filter source cell. A panel with no corner provably below the boundary is refused as PrivacyExtent; partly black panels remain possible. Enlargement uses the unchanged replicated-edge bilinear sampler; minification uses the unchanged projective source-cell area sampler. Source pixels, transforms and resource budgets are unchanged.

The private numerical enclosure rounds every subtraction and multiplication outwards to the adjacent representable binary64 values (`next_down`/`next_up`). Exact input coordinates start as singletons. A difference encloses the rounded result between its two neighbours; interval products take the extrema of all four endpoint products and expand both endpoints; final subtraction uses opposite endpoints and expands again. Induction over these operations encloses the real cross product on the supplied f64 operands, including cancellation and rounding of the bounds themselves. Adjacent-value expansion also encloses underflow through zero and subnormal values, unlike a relative-only epsilon. No fixed tolerance, slope division or final-result-only bound is used. Nonfinite arithmetic cannot prove safety; construction refuses nonfinite enclosures at source-domain extremes before sampling. Valid u32 raster coordinates and differences have magnitude at most `2^32`, and products at most `2^64`, far inside f64's finite range; interval expansion leaves ample range. The public thin-raster fixture actually allocates 262,144 × 8 pixels and tests translated small offsets; it does not claim a valid near-u32-sized allocated raster. The caller must independently review all supplied extents.

Shared projective mathematics and sampling live in `shared-kernel`. `DetectionBox::rectify` uses those same primitives while retaining its source-scale, integer-centred text-line samples and anticlockwise tall-line rotation. Recognition lines still come from the original raster; normalised panels are layout evidence only. The existing pixel and BGR tensor goldens remain unchanged.

## Working-panel luma

Each upright panel has its own fixed 256-bin histogram. For each filtered RGB pixel the code is (2126 R + 7152 G + 722 B) / 10000, rounded to the nearest integer with halves rounded up. This measures eight-bit code values. It cannot identify a transfer function or physical brightness.

`PreparedPanel::tone()` counts a working pixel only when every source pixel with positive filter weight falls outside the privacy mask. Real black pixels count. A mask fill, even mixed with visible content, cannot shift the levels. No eligible pixels yields `None`. For N samples the black and white points use one-based ranks ⌈N × 0.01⌉ and ⌈N × 0.995⌉ in ascending order.

`normalised_luma()` streams the masked raster in row-major order for layout work. It clamps to the measured interval and maps it linearly onto 0–255 with the same rounding rule. Equal levels or absent measurements yield no stream. The recogniser and crop dump keep the original masked RGB samples. Synthetic tests in [panel_tone.rs](../crates/recognition/tests/panel_tone.rs) cover separate panel levels, rank boundaries, colour weights, masked filter footprints and the flat case.

## Comparing tones with an SDR reference

For a prepared panel or a rectangular card region, `measure_tone` accepts a row-major stroke mask covering the exact rectangle. Coordinates are half-open in the upright panel. An empty or out-of-range rectangle, a mismatched mask or a region without eligible pixels yields no measurement. The region and mask must describe the same panel. Neither the stroke mask nor the source pixels are retained by the result.

The panel keeps one exclusion bit per output pixel, rounded up to whole bytes separately for each panel. At the combined pixel limit the two maps need at most 524,289 bytes. Exclusion follows the original filter footprint even when a masked sample has the same RGB value as a real black pixel. Each comparison visits the region once with fixed-size histograms.

- All eligible pixels contribute to p1, p99.5 and median HSV saturation. For a non-black pixel the saturation code is 255 × (maximum − minimum) / maximum across RGB, rounded half up. Black has code zero. The median uses the nearest rank, including for even counts.
- Only eligible stroke pixels contribute to the clipping comparison. A stroke counts once if any colour channel reaches 255. Integer cross-products compare the increase in this fraction with the minimum excess in thousandths. Bright backgrounds and the alpha channel have no vote in this comparison.
- A `ToneProfile` requires measured SDR evidence and supplied limits for the corresponding region, capture method and layout. Its reference must have normal levels, non-zero median saturation, enough strokes and enough remaining headroom for the clipping test. No production profile is selected by default.

A raised black point or compressed range gives a low-contrast finding. The suspected PQ subtype additionally requires raised black, reduced white and low saturation relative to the reference. This describes the observed codes and does not identify a transfer function. Excess clipping can occur alongside either subtype. Too few strokes leave clipping unmeasured while preserving any contrast finding.

Either finding caps an individual or fused numeric score at 0.75. An incomplete comparison without a positive finding yields no score. Suspected PQ, excess clipping and missing stroke evidence require text support for tab colour and exclude the status-colour witness. The [synthetic tests](../crates/recognition/tests/panel_tone.rs) use explicit comparison limits. Automatic masks, paired SDR/HDR calibration, application of the cap in fusion and user-facing advice are still outstanding. The crop dump still reports uncalibrated tone.

## Card completeness and text size

[`assess_layout`](../crates/recognition/src/card_layout.rs) evaluates one prepared capture and up to 128 supplied candidates. `ListViewport` starts below the tabs and ends at the lower shop frame. Use a positive clearance of 1–499 thousandths of the larger of the two side heights. The caller supplies the fraction explicitly. The 50 used in [tests](../crates/recognition/tests/card_layout.rs) is a synthetic example. The production profile still needs calibration.

Supply border heights at both rectified panel edges. Both borders must be detected and both ends must clear the viewport by at least the margin. An estimated border or insufficient clearance gives `PartialCard`, even with legible fields. A partial can provide only a gap hint when its whole name, including any second line, fits between both borders and clears the viewport margin. No price measurements from partials enter the result. Decisions keep their input indices. Only complete cards appear in `complete_indices()`, ordered by upper border at the centre of the panel.

[`measure_card_borders`](../crates/recognition/src/card_borders.rs) checks proposed border positions against this capture's stretched shop luma. It treats even a supplied `Detected` edge as an estimate. Give a search radius of 1–100 thousandths of panel width. The two bands of one card must be disjoint. A fitted line entering another candidate's band cannot verify either prediction. The full gradient footprint, including the pixels beside each transition, must stay inside the list and clear the privacy mask.

Up to 32 evenly spaced columns supply a robust line fit. A stroke needs two opposite transitions. The contrast threshold is half the median column peak, rounded up. The fit uses the panel-edge tolerance of 0.75% of width plus half a pixel. At least three quarters of the columns must support the line, with no gap wider than one eighth of the panel. Adjacent supported strokes must touch and agree in polarity. The worst-case total across both passes on all proposed borders is limited to 16,777,216 sampled pixels per call. This excludes the single luma buffer, bounded by the prepared panel size.

[Tests](../crates/recognition/tests/card_layout/borders.rs) use synthetic strokes of both polarities at two scales. They cover skew, opposing scroll cuts with visible digits, off-screen neighbours, competing lines, isolated probe hits, disconnected strokes, shared borders and input order. These tests establish no detection rate on game captures.

[Text size](../crates/recognition/src/text_height.rs) uses independently supplied ink spans at the actual digit columns, strictly inside the interpolated card edges. Use an empty slice for an unavailable measurement. A detector box, a resized line or a CTC interval cannot establish ink height. The projective displacement between the top and bottom is calculated before rounding the two absolute positions. Both source axes contribute to the distance in the decoded raster, including when intake reduced its resolution. [Tests](../crates/recognition/tests/card_layout/text_height.rs) exercise perspective, magnification, tilted borders and exact threshold neighbours.

The smallest observed complete-card height below 6 px means `TextTooSmall` and requires correction. Otherwise, a missing complete-card measurement or no complete cards gives `Unmeasured`. Missing evidence cannot qualify a field for automatic acceptance. With all measurements present, a minimum below 8 px gives `SmallText` and requires at least confirmation. At 8 px and above `Normal` removes only the size restriction. `location_text_size` applies the same thresholds to the separate location panel. An invalid viewport, contradictory borders, invalid measured spans or more than 128 spans in one assessed field refuse the whole respective assessment. The result contains no recognised values or pixels.

## Shop side and sections

Use `CaptureLayout::read_shop` for text or `read_shop_with_tabs` for the text and tab comparison together. Supply the same prepared capture used for layout. The [Small reader](../crates/adapter-ocr/src/text_detector.rs) receives only the upright shop raster. It emits one line at a time and discards the crop and free text. A failed read, an invalid quadrilateral, overlapping complete cards, more than 1,000 observations or a line exceeding 4,096 UTF-8 bytes invalidates the pass.

The [shop reader](../crates/recognition/src/shop_sections.rs) recognises English section names between cards and within the list. All four corners must clear detected and estimated card boundaries. An OUT OF STOCK line on a sell card therefore has no side vote. A SHOP QUANTITY label supports Buy only when every complete card contains one and at least one card is complete. An independent toggle must align to just one label on its left in the same gap. The nearest preceding header applies to each complete card in screen order. Overlapping headers leave the affected section unresolved. Contradictory toggles withhold the card. The result retains original candidate indices. Cards before the first visible header await stitching. The local supported list excludes those cards, collapsed sections, SELLABLE CARGO and NO DEMAND. NO DEMAND supplies no side evidence.

`TabFills` takes two disjoint rectangles above the list, Buy on the left, and separate positive margins in eight-bit codes. Both mean panel-normalised luma and mean HSV saturation must lead by at least their margins. Flat luma, invalid bounds, missing unmasked samples or contradictory comparisons give no colour vote. Conflicting witnesses require manual selection. So do insufficient evidence and colour alone with suspected PQ, clipped highlights or unmeasured clipping.

[Section tests](../crates/recognition/tests/card_layout/shop.rs) and [tab tests](../crates/recognition/tests/panel_tone/tab_fill.rs) use synthetic geometry and pixels. Automatic geometry, real-image recall, threshold calibration, cross-capture continuity and the selection UI remain open.

## Numeric field assignment

Call [`CaptureLayout::assign_numbers`](../crates/recognition/src/numeric_fields.rs) on the assessed shop layout. Supply a [`NumericProfile`](../crates/recognition/src/numeric_profile.rs) with the minimum horizontal centre as a fraction of panel width, the two lower field boundaries as fractions of local card height and the price precision policy. The fractions are strictly between zero and one. The quantity ends above the price. Production calibration remains open.

Supply up to 1,000 observations in the same rectified panel, with at most 4,096 UTF-8 bytes per line. A candidate for a glued quantity uses the four corners of its numeric segment and the full original spelling with independently matched name fragments. Invalid quadrilaterals, excessive input or any overlap between a complete card and another candidate refuse assignment. A shared card edge is allowed. Each corner must fall strictly inside the same field band at its own column, with a round-off allowance of eight machine epsilons times panel height. Touching a separator gives no assignment.

Only complete cards get results, in screen order with their original indices. Position and the printed unit select at most one role per observation. A missing unit gives no match. Currency evidence excludes a quantity. A recognised unit on an unreadable number still competes for its field. Multiple matches stay ambiguous regardless of order. Only a sole match reaches its parser, with its input index retained. The result carries no image or original text. It cannot approve a value.

[Tests](../crates/recognition/tests/card_layout/fields.rs) exercise sloping boundaries, clipped and overlapping cards, competing boxes, attached names, unit variants, currency evidence and resource limits. The [annotation test](../tools/ocr-eval/src/corpus/numeric_tokens.rs) places verified price and quantity pairs on a synthetic card. This checks assignment and parsing independently of detector accuracy.

## Offline crop dump

Run the existing eval package with explicit files and a new absolute output directory:

```powershell
cargo run --locked --offline -p ocr-eval -- prepare-panels --image <capture> --geometry <supplied.json> --output <new-absolute-directory>
```

Keep scratch inputs and dumps under the task's `D:/Coding/Agents/Temp/codex/` directory on the owner's Windows machine. No image or raw pixel data is printed. The small stdout receipt reports one capture, two crops, automatic locate not run and recognition not run. A successful dump contains only `shop.png`, `location.png` and `geometry.json`. The directory is created exclusively beneath an existing directory without links/reparse points; an existing destination is refused. Unix directories are owner-only; Windows inherits the selected private parent's ACL. An output failure removes the newly owned files/directory or reports incomplete cleanup. Encoding and byte-budget failures occur before directory creation.

The independent input manifest is separate from `expected.json` and has exactly these fields; replace the hash and coordinates with reviewed evidence:

```json
{
  "schemaVersion": 2,
  "imageSha256": "<64 lower-case hexadecimal characters>",
  "rasterDimensions": [8, 8],
  "provenance": "manual",
  "shop": {"corners": [[2,2],[6,2],[6,6],[2,6]], "output": [4,4]},
  "location": {"corners": [[0,2],[2,2],[2,5],[0,5]], "output": [4,6]},
  "header": [[0,0],[8,0],[8,2.25],[0,2.25]],
  "limits": {
    "maxSide": 64,
    "maxTotalPixels": 1024,
    "maxSampledPixels": 4096,
    "maxOutputBytes": 65536
  }
}
```

`provenance` accepts only `manual` (explicitly supplied geometry) or `profile`; neither means owner approval or automatic anchor/frame success. The exact geometry file hash binds the supplied conditions. `imageSha256` binds the exact source bytes passed to the existing bounded decoder; `rasterDimensions` must match its decoded raster. Input and output use schemaVersion 2, with output policy `full_width_upward_through_header_supporting_bottom_edge`. Schema-one input is refused with explicit regenerate-and-review guidance. Historical schema-one sidecars, hashes and dumps remain immutable evidence: regenerate versioned source-bound geometry and review it; changing only the version does not validate a proposal. Output metadata preserves source/geometry hashes, intake reduction provenance, supplied corners/header, the full-width upward-closed mask policy, output sizes and both homogeneous matrices. Pixel coordinates, original source-scale evidence and normalised layout pixels remain separate.

Each invocation admits exactly one capture, two crops and one metadata file. Geometry input/output metadata is bounded at 64 KiB; image input uses the existing 200 MiB/100 MP intake limits and 20 MP decoded pixel budget. All supplied limits must be positive and may only tighten the initial hard bounds: 4,096 output pixels per side, 4,194,304 combined output pixels, 128,000,000 candidate source cells across both filters and 32 MiB combined PNG/metadata bytes. These are bounded instrument defaults, not calibrated panel-size or performance acceptance. The current command does not batch a corpus or choose working dimensions from a calibrated reference-glyph profile.

## Evidence and remaining gates

The tool explicitly reports text size as unavailable/not measured and tone as unavailable/uncalibrated. Missing source price-cap measurements, profile SDR references and paired tone thresholds cannot become absolute-RGB classifications, clipped-highlight findings on ordinary SDR glyphs, resolution coverage or confidence changes. Images, Golden values, verified flags, Fan Kit assets, licences and dependency pins are unchanged.

Header validation across real detector outputs, release profile calibration and automatic discovery of the viewport, card candidates and glyphs remain open. The layout check can measure borders around supplied predictions. Tone calibration, confidence, repair, fusion, stitching, Scan persistence and capture lifecycle remain open.

Before a new raw-read sweep, independently place/review geometry and inspect dumps for **all 174 available public captures**, recording missing/failed/refused cases rather than selecting successful crops. Start development review with all 89 complete/partial observations in the 19 MIC-L2/Orbituary additions (62 complete, 27 partial); they are inspected development data, not an untouched holdout. Cargo-only clipping stays partial. No corpus-wide crop review or model inference has been performed by this implementation, and no geometry proposal is automatically promoted to verified Golden data.
