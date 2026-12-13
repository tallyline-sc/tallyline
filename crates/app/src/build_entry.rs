// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Headless identity and translation export before the native bootstrap port.

use crate::api::model::{BuildInformation, BuildInformationError};
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;
use tallyline_adapter_files::api as files;
use tallyline_ui::api as ui;

const BUILD_INFO: &str = "--build-info";
const EXPORT_TEMPLATE: &str = "--export-language-template";

const MAX_ARGUMENTS: usize = 64;
const MAX_REPORT_BYTES: usize = 1024;

/// Handles public build information and offline translation export before desktop startup.
///
/// The identity query reads no files. The template uses only bundled sources and a new
/// en-GB directory under the caller's explicit destination.
///
/// # Errors
/// Returns invalid metadata or arguments, output or export failures, or desktop errors.
pub fn enter_application(
    arguments: impl IntoIterator<Item = OsString>,
    information: Result<BuildInformation, BuildInformationError>,
    output: &mut impl Write,
    desktop: impl FnOnce(BuildInformation) -> Result<ExitCode, Box<dyn std::error::Error>>,
) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let information = information?;
    let arguments: Vec<_> = arguments.into_iter().take(MAX_ARGUMENTS + 1).collect();
    if arguments.len() > MAX_ARGUMENTS {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "too many application arguments",
        )
        .into());
    }
    match arguments.as_slice() {
        [option] if option == BUILD_INFO => write_information(&information, output)?,
        [option, directory] if option == EXPORT_TEMPLATE => {
            export_template(Path::new(directory))?;
        }
        args if args.iter().any(|argument| headless_argument(argument)) => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "usage: tallyline --build-info | --export-language-template <absolute directory>",
            )
            .into());
        }
        _ => return desktop(information),
    }
    Ok(ExitCode::SUCCESS)
}

fn headless_argument(argument: &std::ffi::OsStr) -> bool {
    [BUILD_INFO, EXPORT_TEMPLATE].iter().any(|option| {
        let bytes = argument.as_encoded_bytes();
        bytes == option.as_bytes()
            || bytes
                .strip_prefix(option.as_bytes())
                .is_some_and(|rest| rest.starts_with(b"="))
    })
}

fn export_template(parent: &Path) -> Result<(), files::model::PrivateArtifactError> {
    let directory = files::create_template_directory(parent)?;
    for (name, source) in ui::language_template() {
        files::write_private_artifact(&directory.join(name), source.as_bytes())?;
    }
    Ok(())
}

fn write_information(information: &BuildInformation, output: &mut impl Write) -> io::Result<()> {
    let kind = information.kind().label();
    let tag = json_option(information.release_tag());
    let commit = json_option(information.source_commit());
    let rustc = env!("TALLYLINE_RUSTC_VERSION");
    let target = information.target().triple();
    let version = information.version();
    let report = format!(
        "{{\"kind\":\"{kind}\",\"product\":\"tallyline\",\"release_tag\":{tag},\
         \"rustc_version\":\"{rustc}\",\"schema_version\":2,\"source_commit\":{commit},\
         \"target\":\"{target}\",\"version\":\"{version}\"}}\n"
    );
    if report.len() > MAX_REPORT_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "build information exceeds its output bound",
        ));
    }
    output.write_all(report.as_bytes())?;
    output.flush()
}

fn json_option(value: Option<&str>) -> String {
    match value {
        Some(value) => format!("\"{value}\""),
        None => "null".to_owned(),
    }
}
