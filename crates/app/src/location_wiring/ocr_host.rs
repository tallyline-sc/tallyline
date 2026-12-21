// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Platform checks shared by the packaged OCR runtime and its acceptance probe.

use tallyline_adapter_ocr::api::model::{RuntimeHostChecks, RuntimeHostError};
use tallyline_adapter_platform::api as platform;
use tallyline_adapter_platform::api::model::{CrtModuleVersion, OcrNativeError};

pub(crate) fn checks(
    versions: impl Fn(Vec<CrtModuleVersion>) -> Result<(), RuntimeHostError> + Send + Sync + 'static,
    failure: impl Fn(OcrNativeError) + Clone + Send + Sync + 'static,
) -> RuntimeHostChecks {
    let before_failure = failure.clone();
    RuntimeHostChecks::new(
        move |_| {
            platform::restrict_ocr_dll_search().map_err(|error| {
                before_failure(error);
                RuntimeHostError::SearchPolicy
            })
        },
        move |path| {
            let modules = platform::verify_ocr_native_modules(path).map_err(|error| {
                failure(error);
                match error {
                    OcrNativeError::CrtTooOld { .. }
                    | OcrNativeError::InvalidVersion(_)
                    | OcrNativeError::MissingModule(_) => RuntimeHostError::CrtPrerequisite,
                    OcrNativeError::UnsupportedTarget
                    | OcrNativeError::InvalidPath
                    | OcrNativeError::SearchRestriction
                    | OcrNativeError::AlreadyMapped
                    | OcrNativeError::ModuleQuery(_)
                    | OcrNativeError::ModulePath(_)
                    | OcrNativeError::MappedFileMismatch
                    | OcrNativeError::InvalidModule => RuntimeHostError::MappedLibrary,
                }
            })?;
            versions(modules)
        },
    )
}
