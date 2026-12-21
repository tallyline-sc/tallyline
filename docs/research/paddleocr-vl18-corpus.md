# Reading Tallyline shop cards with Small, Tiny and PaddleOCR-VL-1.8

> **Doc type:** Historical record — Windows development experiment on 17 December 2026 and shop preview replay on 20 December. Last reviewed: 2026-12-20.

**Keep PP-OCRv6 Small in the desktop app.** The revised price reader recovered 337 more exact prices from the same Small output. The new card and heading checks also improved which readings the preview could associate with a card. PaddleOCR-VL-1.8 could supply useful second readings, particularly for zero stock, but produced five wrong prices under the permissive scoring rule. Small read all five correctly. Keep VL, Tiny and the research runtime outside the product.

## What was measured

This experiment used the seven verified sets from the [public corpus](../../corpus/README.md#entries). The later Levski 5.0.0 intake is outside this measurement. The frozen inputs cover 174 captures, 622 complete card appearances and 236 partial appearances. The same commodity can occur on several screens. The denominator counts each appearance once. The 236 partials count only for boundary checks and a separate name comparison. The observations include 44 Buy captures with 160 complete cards and 130 Sell captures with 462.

All three profiles received the same 174 individually reviewed, upright, masked shop panels at native extent. The [preparation procedure](../panel-preparation.md#evidence-and-remaining-gates) uses supplied geometry. Verification covered the corpus manifest, annotations, individual review receipts, source identity, geometry and panel hashes. No full screenshot, account balance, location selector, prior price, expected answer or other reader's answer went into inference. All inference ran locally. No new LFS fetch was needed.

The results answer three separate questions.

1. Can a reader transcribe a field when the scorer can use annotated names and order to locate it?
2. Can Tallyline find a complete card and assign a field using only the panel and detected lines?
3. Can it also identify the relevant open section in that image?

Only the second and third questions use the public shop preview. None establishes fully automatic capture, a valid UEX ID, a confirmed Draft field or permission to send. This is development data used to design the rules. There is no independent holdout.

## Classic OCR

Both profiles use the supplied Small recogniser and its dictionary. **Small** uses the Small detector. **Tiny** changes only the detector. The [runtime probe](../../crates/app/examples/README.md) recorded 8,850 and 7,694 lines respectively. Replaying the same lines held the model output fixed. Removing just the two additional column ranges left the original probe data unchanged.

| Exact results out of 622 | Small | Tiny |
|---|---:|---:|
| Complete names used as anchors | 617 | 613 |
| Original whole-price parser | 164 | 153 |
| Revised parser without image alignment | 276 | 241 |
| Revised parser with image alignment | **501** | **466** |
| Wrong prices selected by the diagnostic | 0 | 0 |
| Prices without a single literal result | 121 | 156 |
| Literal stock quantities | 204 | 203 |
| Stock status phrases | 617 | 613 |

The [reader](../../crates/adapter-ocr/src/ctc.rs) maps the first emitted character through the actual resize, right padding and blank frames. The [shape check](../../crates/recognition/src/currency_mark.rs) independently finds the printed mark and the next separate component. An emission wholly inside the mark can explain a spurious prefix. An emission wholly inside the next component preserves the leading digit. Overlap, uncertain geometry and insufficient evidence leave the choice unresolved. The [parser](../../crates/recognition/src/price_token.rs) also handles one leading ASCII space or a space after the sign. A lower-case Greek alpha needs a measured mark and a following digit. No price prior resolves this choice.

- Small gained 112 readings without alignment and another 225 with it. Of the latter, 157 removed a prefix and 68 preserved a digit. Tiny gained 88 and 225, with 167 successful removals and 58 preserved digits. One further Tiny removal yielded no admissible number.
- Of **227 genuine prices starting with 1, 8 or 9**, Small recovered 14, 37 and 155 across the three steps. Tiny recovered 8, 33 and 141. No observed alignment stripped an already correct number or retained a prefix whose removal alone gave the reference price.
- The 121 unresolved Small cases comprised five missing name anchors and 116 unresolved prices. Tiny had nine missing anchors, one absent price and 146 other unresolved prices, including the unsuccessful removal.
- Only two of 418 zero quantities were literal zero for either classic profile. Isolated `O SCU` or `OSCU` yielded a review hint for 397 Small and 396 Tiny cases. All matched zero here. A letter cannot populate a stock field. Small read 202 of 204 non-zero quantities literally and Tiny read 201.

### Association in the desktop preview

An offline detector replay passed the original boxes and text into [`read_shop_preview`](../../crates/recognition/src/shop_preview.rs). It used the original shop pixels, rectified the recorded price regions and supplied the measured emissions when available. It used an empty reference snapshot to avoid rewarding a catalogue guess. The replay checked panel pixels for equality after preparation. Name resolution, automatic corner detection and stitching across captures were outside this test.

The original border profile proposed 56 complete outlines in 23 panels. Checking two neighbouring cards against four measured borders and their shared gutter raised this to **399 in 138 panels**. The resulting 477 candidates included 78 partial outlines. None of the 399 complete candidates mapped to an annotated partial in this review. A further 223 complete appearances lacked a complete outline. Quantities displaced by a Buy label require both the independent label and the lower price. On the same 399 cards this raised the literal stock count from 32 to 104 for Small and from 32 to 108 for Tiny.

| Replay observation | Small | Tiny |
|---|---:|---:|
| Complete candidates with evidence | 399 | 399 |
| Exact prices assigned to a candidate | 326 | 288 |
| Exact literal quantities assigned | 104 | 108 |
| Both price and quantity | 91 | 89 |
| Exact cargo-size lists supported by the outlines | 22 | 12 |
| Price, quantity and sizes on the same candidate | 19 | 12 |
| Captures with a side decision, Buy / Sell | 28 / 5 | 29 / 5 |
| Candidates on those captures | 86 | 89 |
| Locally supported rows before heading changes | 7 | 20 |
| Locally supported rows after heading changes | **31** | **31** |
| Local exact prices / quantities / size lists | 24 / 17 / 10 | 23 / 19 / 7 |
| Local rows with both price and quantity | 14 | 15 |
| Local rows with all three | 8 | 7 |

For scoring, price and quantity line indices identified 395 Small and 392 Tiny candidates against the separately matched annotations. These accounted for 322 and 284 exact prices and 102 and 105 exact stock quantities. A subsequent visual check linked the remainder by card position and screen order. The extra mappings were 006/0→2, 027/0→2, 038/0→2 and 058/2→4 for both, plus 030/0→2, 048/1→2 and 117/1→3 for Tiny. The first number is the panel sequence, followed by the zero-based candidate index and the annotated screen order. No assigned value, side or supported heading disagreed with these references. Manual scoring cannot establish general precision.

Only 72 of 622 complete cards in 21 panels had an annotated preceding, expanded, supported heading for their section in the same capture. Of those, 41 lacked a complete outline. The [heading reader](../../crates/recognition/src/header_lines.rs) recognised all 31 remaining cases on 11 panels after handling joined words and independently corroborated word pairs. The other 368 candidates lack matching local heading evidence. They need a compatible adjacent capture or review. A side alone does not establish a section.

The heading replay used the 17 December probe receipts. Rejecting ambiguous shared toggles, requiring stronger vertical alignment on split labels and recognising minus signs preserved the replay output byte for byte. Removing the fixed minimum height from the mark check preserved every replayed numeric value. A separate search tested all columns in short `/SCU` crops without recorded spans that could be affected. It found three Small and four Tiny additional possible shapes. Every such token began with 2, 3, 4 or 7, outside the alignment rule. Scale and polarity tests are in [the combined field tests](../../crates/recognition/tests/card_layout/combined.rs).

## Local VL-1.8 comparison

All 174 jobs produced non-empty text, with 173 distinct output hashes. Two Levski captures (149 and 150) had different input hashes and identical text. Both count. Nine panels had repeated, reversed or stacked names that precluded safe field association (003, 004, 048, 066, 076, 084, 087, 091, 146). That withheld 36 complete cards. Another 22 lacked a name and two had uncertain boundaries. The remaining 562 had an anchor. Four extra catalogue mentions did not match the panel's annotations.

| Field across 622 complete appearances | Exact | Wrong | Withheld | Missing or malformed |
|---|---:|---:|---:|---:|
| Price, permissive symbol diagnostic | 552 | **5** | 60 | 5 |
| Price, strict text diagnostic | 164 | 0 | 60 | 398 |
| Literal stock quantity | 404 | 0 | 60 | 158 |
| Stock status | 554 | 0 | 62 | 6 |
| Permissive price and stock together | 397 | 5 | 60 | 160 |
| Permissive price, stock and status together | 389 | 5 | 62 | 166 |

The permissive score accepts one leading currency, mathematical or other symbol and unmarked digits. It answers whether the digits survived transcription. The strict score accepts `¤` or an unmarked integer starting outside 0, 1, 8 and 9. It has no glyph locations. Strict scoring withheld all five errors but also gave up 388 correct prices. The corresponding strict text counts from the classic scorers were 276 and 241. The association methods differ, so these counts cannot rank the underlying architectures in isolation.

| Panel / screen order | Commodity | Reference price | VL reading | Small reading |
|---|---|---:|---:|---:|
| 019 / 4 | Luminalia Gift | 5,000,000 | 8,500,000 | 5,000,000 |
| 024 / 2 | Astatine | 3,600 | 3,500 | 3,600 |
| 062 / 2 | Torite | 6,900 | 86,900 | 6,900 |
| 062 / 3 | Aslarite | 5,100 | 85,100 | 5,100 |
| 062 / 4 | Ouratite | 46,000 | 846,000 | 46,000 |

Both readers got 443 prices right. VL supplied an exact price where Small abstained on 109 cards, including 28 under strict scoring. Small alone read 53 where VL withheld or lacked a result, plus the five VL errors. Neither produced a correct value on 12. There were no joint wrong prices under these rules. These are retrospective intersections. No automatic fallback, fusion or user-facing confidence threshold was tested.

VL preserved 202 of the 227 genuine leading 1, 8 and 9 prices under permissive scoring. It supplied 237 of 418 literal zeros and 167 of 204 non-zero quantities. Never infer zero from an inventory status.

Four outputs reached the 512-token cap (048, 050, 084 and 146). The table retains all their cards. Excluding them leaves 607 cards, 548 permissive prices right, five wrong, 49 withheld and five unsupported. Strict price, literal stock, status and all three permissive fields were exact on 164, 400, 550 and 385 respectively.

### Names, ammunition and cargo sizes

VL matched 564 complete names. The two uncertain boundaries affected numbered ammunition. Of 101 partial cards with a name, Small matched 94, Tiny 92 and VL 91. No partial was credited as a complete field.

| Ship Ammunition | Cards | Small names | Tiny names | VL names | VL anchored |
|---|---:|---:|---:|---:|---:|
| Size 1 | 8 | 6 | 6 | 7 | 7 |
| Size 2 | 9 | 9 | 8 | 9 | 8 |
| Size 3 | 8 | 8 | 8 | 8 | 8 |
| Size 4 | 8 | 8 | 8 | 6 | 6 |
| Size 5 | 8 | 8 | 8 | 6 | 6 |
| Size 6 | 8 | 8 | 8 | 6 | 6 |
| Size 7 | 10 | 10 | 10 | 8 | 7 |
| Numbered total | 59 | 57 | 56 | 50 | 48 |
| Unsized | 4 | 4 | 4 | 4 | 4 |

Fourteen ammunition cards have no reference ID. No experiment filled one in. Agreement does not waive the [per-card choice](../user/desktop.md).

**Container sizes are a separate field.** For the 587 complete cards with a reference list, a post-hoc VL text check found 512 exact ordered lists, 51 unassociated cards, 16 without a readable list and eight with multiple candidate lists. Only single candidates counted. It required one entire numeric line directly after `CARGO SIZE` or `CARGO SIZES`, optionally preceded by `AVAILABLE`, with SCU in parentheses or square brackets. No single candidate disagreed. Of the 35 null references, 26 had no readable list and nine lacked an association. This scorer had access to the expected name and panel order. It never checked the printed boxes. The app requires outline support before suggesting a list.

### Results by source and side

All cells count appearances. Tiny uses Small recognition throughout. VL prices use permissive symbol scoring. Quantities are literal. A dash in the capture description means unrecorded conditions.

| Capture group | Images | Complete | Original Small | Small | Tiny | VL right / wrong | Stock Small / Tiny / VL |
|---|---:|---:|---:|---:|---:|---:|---:|
| 3840 × 2160, Windows and game HDR on, SC key | 150 | 540 | 136 | 428 | 398 | 482 / 3 | 159 / 158 / 345 |
| 3840 × 2160, HDR and method — | 19 | 62 | 14 | 59 | 54 | 52 / 1 | 27 / 27 / 40 |
| 2000 × 1125, HDR and method — | 5 | 20 | 14 | 14 | 14 | 18 / 1 | 18 / 18 / 19 |
| Buy | 44 | 160 | 67 | 137 | 135 | 127 / 0 | 158 / 157 / 127 |
| Sell | 130 | 462 | 97 | 364 | 331 | 425 / 5 | 46 / 46 / 277 |

| Location | Images | Complete | Original Small | Small | Tiny | VL right / wrong |
|---|---:|---:|---:|---:|---:|---:|
| Levski | 86 | 308 | 47 | 210 | 193 | 287 / 0 |
| MIC-L2 Long Forest Station | 4 | 16 | 10 | 15 | 16 | 8 / 0 |
| Orbituary | 15 | 46 | 4 | 44 | 38 | 44 / 1 |
| Patch City | 11 | 34 | 2 | 30 | 27 | 32 / 0 |
| Pyro Gateway, Stanton | 5 | 20 | 14 | 14 | 14 | 18 / 1 |
| Ruin Station | 27 | 85 | 16 | 81 | 69 | 71 / 3 |
| Seraphim Station | 26 | 113 | 71 | 107 | 109 | 92 / 0 |

In the same order as the three resolution and capture classes above, the preview found 342, 44 and 13 complete candidates. Small assigned 272, 44 and 10 prices and supported 19, 8 and 4 local rows. All seven sets lack annotated price cap heights and text-height bands. The replay measured a separated minimum digit height for only 20 Small prices on 18 panels (17–22 pixels) and 22 Tiny prices on 17 panels (17–21 pixels). These are measured on the supplied shop geometry. They do not reconstruct original source heights. No representative low-height, full metamorphic or HDR acceptance claim follows.

### Matched development subset and crop probes

Panels 020, 025, 041, 063 and 153 contain the same 21 complete cards as the [earlier five-panel comparison](../local-reader-verified-reassessment.md#singles-on-the-same-63-development-fields). The archived Qwen3-VL 2B run scored 20 prices, 18 quantities and 21 statuses exactly. VL-1.8 scored 21, 18 and 20 under permissive scoring. Each gave 59 of 63 with four abstentions. Strict VL gave only five prices. Both revised classic profiles gave 18, 15 and 21, or 54 of 63. No incorrect value was counted on this subset under these rules. Qwen was not rerun and its original prompt, hardware and parser differ.

Three deliberately selected spot checks used whole-pixel rectangles `(x, y, width, height)` from the masked shop's upper left. These probes used raw decoding for the field, card and spotting tasks. Whole panels used the task decoder. The comparison changes more than the crop alone.

| Panel / order | Card | Price field | Whole panel | Field only | Card OCR and spotting |
|---|---|---|---:|---|---:|
| 008 / 3, Ship Decoy Countermeasures | (75, 610, 870, 336) | (710, 735, 224, 64) | 4,293 | `04.293` | 4,293 |
| 019 / 4, Luminalia Gift | (75, 996, 870, 302) | (650, 1081, 286, 67) | 8,500,000 | 5,000,000 | 5,000,000 |
| 025 / 1, Omnapoxy | (74, 308, 890, 188) | (730, 414, 228, 68) | 3,237 | `03.237` | 3,237 |

The field-only crops introduced two leading zeros. Preserve the verified Decoy reference of 4,293. Card OCR and spotting preserved the three prices' digits, but the spotting coordinates were not validated. Three selected examples cannot qualify a crop policy.

## Method and reproducibility

### Scoring

Use exactly one panel per reviewed sequence. For each reader preserve the detected order separately from the scoring order. Compare fields to the frozen transcriptions only after inference. Count a single matching literal as exact and a single different literal as wrong. Withhold an association with competing candidates. Count an absent or malformed value separately. For a joint result check withheld, then missing, then wrong. All ratios in this report use the complete reference population unless specified.

- **Classic.** Normalise names to uppercase letters and digits, including size digits. Join adjacent fragments across at most three lines and prefer the longest exact catalogue key. Duplicate, reversed or colliding complete and partial names prevent association. In units of panel width, name starts range from 0.135 to 0.245. Right fields start at or beyond 0.45 and end at or beyond 0.78. Relative to the name centre, look for a price at +0.02 to +0.12, a quantity at −0.025 to +0.06 and status at +0.024 to +0.174. This is separate from preview geometry.
- **VL.** Normalise case and white space. Keep punctuation, warning marks and ammunition sizes. Allow a shop quantity label interrupting the ammunition name before its size. Prefer the longest literal catalogue name. Require monotone unique matches. Stop before a cargo heading or the next name. Without the heading, require the next expected name or the end of the last card. Stacked names without an intervening unit or cargo heading cannot establish field order.
- **VL fields.** Match entire lines with a whole integer and valid comma or dot thousands groups. Require `/SCU` for price and plain `SCU` without a currency sign for quantity. The permissive price diagnostic allows one symbol in Unicode category Sc, Sm or So. Match recognised stock phrases literally. The recogniser supplied plain text without independently verified glyph spans.

### Hardware and running time

Windows AMD64, Ryzen 9 9950X3D, about 93.7 GiB of RAM. These are elapsed times on a development machine with other activity. The two classic probes paid process and session start-up on each capture. VL reused the loaded model. The probes differ in compilation profile and work performed. Do not compare their timings as a controlled speed ratio.

| One masked panel, milliseconds | Median | p95 | Maximum | Sum over 174 |
|---|---:|---:|---:|---:|
| Small, debug probe including ONNX start and JSON | 5,516 | 6,547 | 7,038 | 952,940 |
| Tiny detection, same probe | 4,584 | 5,341 | 5,698 | 793,806 |
| VL-1.8 on CPU, release, after model load | 45,717.5 | 56,675 | 89,793 | 7,582,214 |

The VL process loaded the checkpoint once per batch (001–035, 036–067, 068–101, 102–138 and 139–174). Each exited successfully. Loading took 1,597–2,328 ms per batch. Panel timing includes image loading, generation, decoding and synchronous output. The 174 panels generated 46,830 tokens and 81,491 bytes of text. The highest observed process peak working set was 7,280,156,672 bytes (6.78 GiB). The separate probes took 3.234–3.667 s per price, 5.741–11.8 s per card and 28.399–62.453 s per spotting request. Their highest observed peak was 8,549,830,656 bytes. No comparable classic peak, GPU memory, game interaction or packaged application measurement was taken.

### Pinned inputs and procedure

1. Use the [verified masking procedure](../panel-preparation.md#evidence-and-remaining-gates) and the original order of the 174 panels. Check the per-panel receipts. Keep the masked inputs, recognised text and temporary model files out of the repository.
2. Run the [classic probe](../../crates/app/examples/README.md) once with the [Small assets](../../crates/adapter-ocr/assets/small/SHA256SUMS), then with Tiny detection at the same native extent. Use `price_token.rs` and `numeric_reading.rs` from `503821ec1be4c3cbfceccefcf74e3058ff6a6c9f` with `WholeOnly` and no geometry as the baseline. Compare the same recogniser outputs with and without the first emission span. Keep the original text for adjudication.
3. For VL use the [8 December checkpoint](https://huggingface.co/PaddlePaddle/PaddleOCR-VL-1.8/tree/104b2c073daf3dd0fa96d2f1eca46c5002f0e6f5) and [oar-ocr-vl 0.11.2](https://github.com/GreatV/oar-ocr/releases/tag/v0.11.2) with default features disabled. The isolated release build used Rust 1.100.1, native CPU optimisation, Candle core and nn 0.11.1, tokenizers 0.23.2, onig 6.5.3 and onig_sys 69.9.3. The dependency selection used the seven-day cut-off. None is added to the application by this experiment.
4. Hold the verified model files and masks open against modification. Load with `PaddleOcrVl::from_dir` on `Device::Cpu`. Use one image at a time, the OCR task, `generate_tokens` with limit 512 and the text component of `decode_tokens`. Use 12 Rayon threads, disable tokeniser parallelism and run below normal priority. Sample private bytes and elapsed time every 500 ms with limits of 16 GiB and 29 minutes per batch. No layout pipeline, remote inference, Ollama service, GGUF execution or model download during inference.
5. Apply the scoring rules above. For the preview, replay the boxes against the original masked pixels, compare by line index, then check unmatched rows by position. The fingerprints below identify this run. They cannot establish the provenance of a new output on their own.

| File or receipt | SHA-256 |
|---|---|
| Input manifest | `6a6c86b544b76f5883c405d904b3121adaf5d6fc321633196312eaffc9b9ed3b` |
| Checkpoint inventory | `74c7416d3df7597bd5328dbba35644bf8b9de1785c822876c437ce1753e79f47` |
| model.safetensors | `f81de9c1db9fa5efcc0e7b330ae139303293706c071bbaeea2b0e8cd21c66b61` |
| tokenizer.json | `c8a215a59183d0d0781adc33bacd3ce6162716f7fd568fb30234a74d69803a7d` |
| config.json | `7dc0128ff592e66934f0894d894fef61a960a9446995801ff98c895b77c0c7f3` |
| preprocessor_config.json | `111872ab1e8bb7fd040ac5087bfced7ab8f011f02139b088cba294964c3b1d0e` |
| chat_template.jinja | `2f27812dab7f333e471884e0c803d807f11953d5453140dfb1aaba234f872bc8` |
| VL research lockfile | `7751694381b3315dcd128329bc39f73afcc12736705bd738b9657fd6f9367fa6` |
| VL research executable | `1965cac2b78bdd8031850d4103b4d7bf5f0fc4c6fbe03648eebcad8fdee54305` |
| Original price parser | `12023d174bc8b857647a7d3c6259567e979184a419149abdff40aff55b34991e` |
| Tiny detector | `193bab7a04fca699a6c82e6abb5b81bdb28177f0abd4062552b04908dafb19f8` |
| Windows ONNX Runtime 1.32.0 | `348c3d29d6995eee37e3451825eaddb7ea7400be3afda6ca2286b12bc775f042` |
| Classic capture probe | `2aeb6d2abf5edea11e2e54953441e0ebb50ee881fa5eca657658627ee6c72ab2` |
| Small output list | `80ec0e7a3d13c60f71268d632733dcb86eca72efafe6cdeacac4af0b57061b07` |
| Tiny output list | `7afb6b4e4b32ef9b41e6b7a4a845f46f3372e044bc0c4b52c8c11ea7811b631f` |
| VL output list | `aee4bbaed3fd7dd29308f6b4bb0772598f61a24d316e4a7ea6c2d08aa49e3412` |

For each output list, sort by three-digit sequence. Join the sequence, one ASCII space and the lowercase SHA-256 of that panel's output. Separate lines with LF. The classic lists have a final LF. The VL list ends after the last digest.

## Implications for Tallyline

The principal gap between 501 exact diagnostic prices and 24 locally supported Small prices lies in card boundaries and visible section evidence. Test more outline shapes and cross-capture continuity on unseen data before loosening association. Continue to require explicit review for ambiguous digits, letter-shaped zeros and uncertain sizes. A future second-reader experiment should target independently bounded cards and measure conflicts on unseen captures with the game running. This experiment supplies no release approval or permission to launch a model in the app.
