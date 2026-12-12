# Desktop resources

`fonts/` holds the approved, unmodified static font files and each family's exact upstream OFL text. The app image keeps this directory as `assets/` next to `tallyline`; a source build may select it explicitly with `--assets`. Provenance and hashes are in `NOTICE` §2.12 and `docs/dependency-pins.md`. Star Citizen Fan Kit images remain in `docs/images/fankit/` and are compiled unchanged into the app by the composition root.

The unmodified upstream OFL texts retain their original line endings and
trailing space. Their narrowly scoped Git whitespace attributes preserve
these legal source bytes; application source formatting is unchanged.

The application embeds the Tabler Icons sprite and the original Tallyline
gamepad drawing from `crates/egui/assets/`. The upstream MIT licence ships
in `legal/tabler/LICENSE`. See `NOTICE` §2.13 for attribution and hashes.
The Material Symbols comparison fixture lives in the design-system example
and stays outside the desktop image.
