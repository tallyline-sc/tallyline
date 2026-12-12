# User and contributor guides

On Linux, Tallyline connects to the local Secret Service for credential storage. If a save has an uncertain outcome, check the stored state before retrying. Never include a key or token in a support report.

> **Doc type:** Living reference — current. Last reviewed: 2026-12-12.

[Corpus capture and annotation](corpus-capture.md) explains reproducible capture ladders, redaction, private snapshots and the offline inspection CLI. [Desktop shell](desktop.md) covers first launch, themes, legal notices, installed and portable storage, and settings errors. Capture and submission workflows remain in progress.

[Adding a language](languages-and-accessibility.md#adding-a-language) introduces the planned offline translation workflow. [Accessibility](languages-and-accessibility.md#accessibility) covers theme choices, keyboard and screen-reader testing, current limitations and support. The current UI uses an English JSON catalogue.

Contributors and maintainers can inspect public API health with the [credential-free UEX contract check](../public-api-contract-drift.md). Its optional CI workflow observes field/type/code metadata and never needs a user's account or screenshots.
