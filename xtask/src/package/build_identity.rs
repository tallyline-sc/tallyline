// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Data-only admission of externally sealed compiled metadata and executable bytes.

use super::Target;
use serde_json::{Value, json};
use std::fs;
use std::io::{self, Write};
use std::path::Path;

const MAX_RECEIPT_BYTES: u64 = 8192;
const MAX_APPLICATION_BYTES: u64 = 512 * 1024 * 1024;

pub(super) fn read(
    application: &Path,
    receipt: &Path,
    seal: &str,
    target: Target,
    tag: &str,
) -> io::Result<Value> {
    let bytes = super::bounded_file(receipt, MAX_RECEIPT_BYTES)?;
    if !hexadecimal(seal, 64) || crate::hashlist::sha256_hex(&bytes) != seal {
        return Err(io::Error::other("prebuilt identity receipt seal mismatch"));
    }
    let value: Value = serde_json::from_slice(&bytes)?;
    if serde_json::to_vec_pretty(&value)? != bytes {
        return Err(io::Error::other(
            "prebuilt identity receipt is not canonical JSON",
        ));
    }
    validate(&value, application, target, tag)?;
    Ok(value)
}

pub(super) fn validate(
    receipt: &Value,
    application: &Path,
    target: Target,
    tag: &str,
) -> io::Result<()> {
    fields(
        receipt,
        &[
            "schema_version",
            "purpose",
            "application_sha256",
            "build_info",
        ],
    )?;
    let report = &receipt["build_info"];
    fields(
        report,
        &[
            "schema_version",
            "product",
            "rustc_version",
            "kind",
            "version",
            "release_tag",
            "source_commit",
            "target",
        ],
    )?;
    let version = super::release_version(tag)?;
    if receipt["schema_version"].as_u64() != Some(1)
        || report["schema_version"].as_u64() != Some(2)
        || report["rustc_version"].as_str() != Some(env!("CARGO_PKG_RUST_VERSION"))
        || report["product"].as_str() != Some("tallyline")
        || report["target"].as_str() != Some(target.triple())
        || report["version"].as_str() != Some(version)
    {
        return Err(io::Error::other(
            "prebuilt metadata differs from package identity",
        ));
    }
    let consistent = match report["kind"].as_str() {
        Some("development") => {
            receipt["purpose"].as_str() == Some("development")
                && version == "0.0.0"
                && report["release_tag"].is_null()
                && report["source_commit"].is_null()
        }
        Some("release") => {
            receipt["purpose"].as_str() == Some("release-metadata")
                && report["release_tag"].as_str() == Some(tag)
                && report["source_commit"]
                    .as_str()
                    .is_some_and(|commit| hexadecimal(commit, 40))
        }
        _ => false,
    };
    if !consistent {
        return Err(io::Error::other(
            "inconsistent prebuilt metadata classification",
        ));
    }
    let digest = receipt["application_sha256"]
        .as_str()
        .filter(|digest| hexadecimal(digest, 64))
        .ok_or_else(|| io::Error::other("invalid prebuilt executable digest"))?;
    if crate::hashlist::sha256_hex(&super::bounded_file(application, MAX_APPLICATION_BYTES)?)
        != digest
    {
        return Err(io::Error::other(
            "prebuilt executable differs from admitted metadata",
        ));
    }
    Ok(())
}

fn fields(value: &Value, expected: &[&str]) -> io::Result<()> {
    if !value.as_object().is_some_and(|object| {
        object.len() == expected.len() && expected.iter().all(|field| object.contains_key(*field))
    }) {
        return Err(io::Error::other(
            "unknown or missing prebuilt identity field",
        ));
    }
    Ok(())
}

fn hexadecimal(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

pub(super) fn write(
    application: &Path,
    report: &Path,
    output: &Path,
    target: Target,
    tag: &str,
) -> io::Result<String> {
    let bytes = super::bounded_file(report, 1024)?;
    let line = bytes
        .strip_suffix(b"\r\n")
        .or_else(|| bytes.strip_suffix(b"\n"))
        .unwrap_or(&bytes);
    let report: Value = serde_json::from_slice(line)?;
    if serde_json::to_vec(&report)? != line {
        return Err(io::Error::other("noncanonical compiled build report"));
    }
    let purpose = match report.get("kind").and_then(Value::as_str) {
        Some("development") => "development",
        Some("release") => "release-metadata",
        _ => return Err(io::Error::other("unknown compiled metadata kind")),
    };
    let digest =
        crate::hashlist::sha256_hex(&super::bounded_file(application, MAX_APPLICATION_BYTES)?);
    let receipt = json!({"schema_version":1,"purpose":purpose,"application_sha256":digest,"build_info":report});
    validate(&receipt, application, target, tag)?;
    let bytes = serde_json::to_vec_pretty(&receipt)?;
    let mut file = fs::File::options()
        .write(true)
        .create_new(true)
        .open(output)?;
    if let Err(error) = file.write_all(&bytes).and_then(|()| file.sync_all()) {
        drop(file);
        fs::remove_file(output).map_err(|cleanup| {
            io::Error::other(format!(
                "receipt write failed ({error}); partial output cleanup failed ({cleanup})"
            ))
        })?;
        return Err(error);
    }
    Ok(crate::hashlist::sha256_hex(&bytes))
}
