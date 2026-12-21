// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Restricts WiX validation output to the reviewed installer diagnostics.

use std::io;
use std::path::Path;

const VALIDATION_FAILURE: i32 = 204;

/// Requires a clean validation or the exact ICE64 pair for the checked folder bindings.
///
/// # Errors
/// Returns an error for any other status, diagnostic or output on stderr.
pub(super) fn check(
    package: &Path,
    code: Option<i32>,
    stdout: &[u8],
    stderr: &[u8],
) -> io::Result<()> {
    let invalid = || io::Error::other("unexpected WiX validation result");
    if !stderr.is_empty() {
        return Err(invalid());
    }
    let package = package
        .to_str()
        .filter(|path| !path.is_empty())
        .ok_or_else(invalid)?;
    let output = std::str::from_utf8(stdout).map_err(|_| invalid())?;
    let mut application = false;
    let mut programs = false;
    for line in output.lines() {
        let diagnostic = line
            .strip_prefix(package)
            .and_then(|tail| tail.strip_prefix(" : "))
            .ok_or_else(invalid)?;
        if warning(diagnostic) {
            continue;
        }
        // ICE64 cannot resolve the properties that bind the two uninstall directories.
        let directory = diagnostic
            .strip_prefix("error WIX0204: ICE64: The directory ")
            .and_then(|tail| {
                tail.strip_suffix(
                    " is in the user profile but is not listed in the RemoveFile table.",
                )
            });
        match directory {
            Some("ApplicationFolder") if !application => application = true,
            Some("UserPrograms") if !programs => programs = true,
            _ => return Err(invalid()),
        }
    }
    match (code, application, programs) {
        (Some(0), false, false) | (Some(VALIDATION_FAILURE), true, true) => Ok(()),
        _ => Err(invalid()),
    }
}

fn warning(diagnostic: &str) -> bool {
    let Some((rule, message)) = diagnostic
        .strip_prefix("warning WIX1076: ")
        .and_then(|tail| tail.split_once(": "))
    else {
        return false;
    };
    matches!(rule, "ICE60" | "ICE61" | "ICE91")
        && !message.trim().is_empty()
        && !message.contains("error WIX")
        && !message.contains("warning WIX")
        && !message.chars().any(char::is_control)
        && !message.contains(['\u{2028}', '\u{2029}'])
}

#[cfg(test)]
#[expect(
    non_snake_case,
    reason = "requirement traceability uses double underscores"
)]
mod tests {
    use std::path::Path;

    const MSI: &str = r"D:/Test run\linked.msi";
    const APPLICATION: &str = "error WIX0204: ICE64: The directory ApplicationFolder is in the user profile but is not listed in the RemoveFile table.";
    const PROGRAMS: &str = "error WIX0204: ICE64: The directory UserPrograms is in the user profile but is not listed in the RemoveFile table.";

    fn accepted(code: i32, stdout: &str) -> bool {
        super::check(Path::new(MSI), Some(code), stdout.as_bytes(), b"").is_ok()
    }

    #[test]
    fn r_nf_2_q_installers__validation_accepts_only_reviewed_warnings_on_success() {
        assert!(accepted(0, ""), "clean output");
        for ice in [60, 61, 91] {
            let warning = format!("{MSI} : warning WIX1076: ICE{ice}: Example warning.\r\n");
            assert!(accepted(0, &warning), "ICE{ice}");
            assert!(!accepted(204, &warning), "missing ICE64 pair");
        }
    }

    #[test]
    fn r_nf_2_q_installers__exit_204_requires_both_exact_folder_errors_once() {
        let first = format!("{MSI} : {APPLICATION}\r\n");
        let second = format!("{MSI} : {PROGRAMS}\r\n");
        let pair = format!("{first}{second}");
        assert!(accepted(204, &pair), "reviewed diagnostic pair");
        let mixed = format!("{second}{MSI} : warning WIX1076: ICE91: File warning.\n{first}");
        assert!(accepted(204, &mixed), "warnings between reversed errors");
        for code in [0, 1, 203, 205] {
            assert!(!accepted(code, &pair), "unexpected exit {code}");
        }
        for output in [
            String::new(),
            second,
            format!("{first}{first}"),
            format!("{pair}{first}"),
            first,
            format!("{pair}unexpected"),
            pair.replace("ApplicationFolder", "APPLICATIONFOLDER"),
            pair.replace("UserPrograms", "Other"),
            pair.replace("table.", "table!"),
            pair.replace("WIX0204", "WIX0240"),
            pair.replace('/', "\\"),
        ] {
            assert!(!accepted(204, &output), "unexpected output {output:?}");
        }
    }

    #[test]
    fn r_nf_2_q_installers__validation_rejects_unrecognised_or_hidden_diagnostics() {
        let package = Path::new(MSI);
        assert!(
            super::check(package, None, b"", b"").is_err(),
            "no exit code"
        );
        assert!(
            super::check(package, Some(0), b"", b"\n").is_err(),
            "stderr"
        );
        assert!(
            super::check(package, Some(0), b"\xff", b"").is_err(),
            "invalid UTF-8"
        );
        for output in [
            "warning WIX1076: ICE60: No path.",
            "different.msi : warning WIX1076: ICE91: Wrong package.",
            &format!("{MSI} : warning WIX1076: ICE64: Wrong severity."),
            &format!("{MSI} : warning WIX1076: ICE92: Unknown rule."),
            &format!("{MSI} : warning WIX1075: ICE61: Wrong warning."),
            &format!("{MSI} : warning WIX1076: ICE60: "),
            &format!("{MSI} : warning WIX1076: ICE60: text : error WIX0204: ICE64: other"),
            &format!("{MSI} : warning WIX1076: ICE60: text\rhidden"),
        ] {
            assert!(!accepted(0, output), "unexpected output {output:?}");
        }
    }
}
