// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Local preview sources and explicit writes of confirmed diagnostic snapshots.

use crate::api::model::BuildInformation;
use std::path::Path;
use tallyline_adapter_files::api::DiagnosticFileExport;
use tallyline_adapter_ocr::api::model::OcrRuntime;
use tallyline_submission::api::CredentialApplication;
use tallyline_submission::api::model::{AccountState, ReleaseToken};
use tallyline_workflows::api::model::DisplayPreferences;
use tallyline_workflows::api::{
    ConfirmedDiagnosticExport, DiagnosticExportApplication, DiagnosticExportFailure,
    DiagnosticInput, DiagnosticPreview, DiagnosticPrivacy, DiagnosticSection,
};

/// Collects only the compiled identity, runtime pin and display preferences.
///
/// # Errors
/// Returns a closed failure if a section exceeds the diagnostic budget.
pub fn preview_local_diagnostics(
    build: BuildInformation,
    settings: DisplayPreferences,
    privacy: &DiagnosticPrivacy,
) -> Result<DiagnosticPreview, DiagnosticExportFailure> {
    let mut metadata = format!(
        "product=tallyline\nkind={}\nversion={}\ntarget={}\nrustc={}\nonnx_runtime_pin={}",
        build.kind().label(),
        build.version(),
        build.target().triple(),
        env!("TALLYLINE_RUSTC_VERSION"),
        OcrRuntime::PINNED_VERSION,
    );
    if let Some(commit) = build.source_commit() {
        metadata.push_str("\nsource_commit=");
        metadata.push_str(commit);
    }
    let identity = DiagnosticInput::new(DiagnosticSection::Build, metadata)?;
    let display = DiagnosticInput::new(DiagnosticSection::Preferences, display_settings(settings))?;
    DiagnosticExportApplication::prepare(vec![identity, display], privacy)
}

/// Saves the acknowledged snapshot once under the chosen private directory.
///
/// # Errors
/// Returns a closed failure if the directory or exclusive write is unavailable.
pub fn save_local_diagnostics(
    directory: &Path,
    export: ConfirmedDiagnosticExport,
) -> Result<(), DiagnosticExportFailure> {
    let mut sink = DiagnosticFileExport::in_directory(directory);
    DiagnosticExportApplication::save(&export, &mut sink)
}

fn display_settings(settings: DisplayPreferences) -> String {
    let theme = settings.theme.key();
    let language = settings.language.key();
    let scale = settings.scale.percent();
    format!("theme={theme}\nui_language={language}\nui_scale_percent={scale}")
}

pub(crate) fn session_preview(
    display: DisplayPreferences,
    session: &CredentialApplication,
    token: Option<&ReleaseToken>,
) -> Result<DiagnosticPreview, DiagnosticExportFailure> {
    let identity = crate::build_info::compiled_build_information()
        .map_err(|_| DiagnosticExportFailure::SourceUnavailable)?;
    let mut secrets = Vec::new();
    let mut identities = Vec::new();
    let variable = if cfg!(windows) { "USERNAME" } else { "USER" };
    let local_name = std::env::var_os(variable);
    if let Some(name) = &local_name {
        identities.push(
            name.to_str()
                .ok_or(DiagnosticExportFailure::InvalidPrivacy)?,
        );
    }
    if let Some(token) = token {
        secrets.push(token.for_validation());
    }
    match session.state() {
        AccountState::Unconfigured => {}
        AccountState::Rejected(_) => return Err(DiagnosticExportFailure::InvalidPrivacy),
        AccountState::Validated { username, .. } => {
            let values = session
                .credentials_for(username)
                .ok_or(DiagnosticExportFailure::InvalidPrivacy)?;
            identities.push(username);
            secrets.push(values.secret_key());
            secrets.extend(values.own_token());
        }
    }
    let privacy = DiagnosticPrivacy::new(&secrets, &identities)?;
    preview_local_diagnostics(identity, display, &privacy)
}
