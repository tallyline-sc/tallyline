// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Diagnostic categories shared by repository policy checks.

use std::fmt;

/// What a rule found wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// A TOML file cannot be parsed, so none of its rules can be checked.
    Unparseable(String),
    /// A `[[package]]` has a source but no checksum.
    PackageWithoutChecksum(String),
    /// A `[[package]]` comes from a source other than the crates.io registry.
    PackageFromOtherSource {
        /// The package as `name version`.
        package: String,
        /// The source the lockfile records.
        source: String,
    },
    /// A top-level section that redirects or overrides dependency resolution.
    ForbiddenSection(String),
    /// A configuration key that changes how Cargo runs the compiler or fetches sources.
    ForbiddenConfigKey(String),
    /// A dependency that names a git repository or an alternative registry.
    ForbiddenDependencyKey {
        /// The dependency name.
        dependency: String,
        /// The offending key.
        key: String,
    },
    /// A path dependency that leaves the workspace.
    PathOutsideWorkspace {
        /// The dependency name.
        dependency: String,
        /// The path as written.
        path: String,
    },
    /// An environment variable that redirects sources or wraps the compiler.
    ForbiddenEnvironmentOverride(String),
    /// A resolving Cargo command without `--locked` (or `--frozen`) before any `--`.
    CargoWithoutLocked {
        /// The one-based line of the command.
        line: usize,
        /// The command as written, starting at `cargo`.
        command: String,
    },
    /// An alias for a resolving Cargo command without `--locked` (or `--frozen`).
    AliasWithoutLocked(String),
    /// The toolchain channel is missing or is not an exact `MAJOR.MINOR.PATCH` version.
    ToolchainNotExact(Option<String>),
    /// The repository no longer excludes the public corpus from automatic LFS downloads.
    CorpusDownloadPolicy,
    /// A checkout step lacks an explicit LFS opt-out at this line.
    CheckoutWithoutLfsOptOut(usize),
    /// A workflow explicitly requests a large file transfer.
    LfsDownload(usize),
    /// A workflow with checkout does not skip automatic smudging throughout.
    MissingLfsSkip,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unparseable(message) => write!(f, "not valid TOML: {message}"),
            Self::PackageWithoutChecksum(package) => {
                write!(f, "{package} has a source but no checksum")
            }
            Self::PackageFromOtherSource { package, source } => {
                write!(f, "{package} comes from {source}, not from crates.io")
            }
            Self::ForbiddenSection(section) => write!(f, "`[{section}]` is not allowed"),
            Self::ForbiddenConfigKey(key) => write!(f, "`{key}` is not allowed"),
            Self::ForbiddenDependencyKey { dependency, key } => {
                write!(f, "dependency `{dependency}` uses `{key}`")
            }
            Self::PathOutsideWorkspace { dependency, path } => {
                write!(
                    f,
                    "dependency `{dependency}` has the path `{path}` outside the workspace"
                )
            }
            Self::ForbiddenEnvironmentOverride(name) => write!(f, "`{name}` is not allowed"),
            Self::CargoWithoutLocked { line, command } => {
                write!(f, "line {line}: `{command}` has no --locked")
            }
            Self::AliasWithoutLocked(alias) => write!(f, "alias `{alias}` has no --locked"),
            Self::ToolchainNotExact(Some(channel)) => {
                write!(f, "toolchain channel `{channel}` is not an exact version")
            }
            Self::ToolchainNotExact(None) => write!(f, "toolchain names no channel"),
            Self::LfsDownload(line) => write!(
                f,
                "line {line}: workflows must not download LFS objects (O-43)"
            ),
            Self::CorpusDownloadPolicy => write!(
                f,
                "keep only [lfs] and fetchexclude = corpus/public/** in .lfsconfig (O-43)"
            ),
            Self::MissingLfsSkip => write!(
                f,
                "set GIT_LFS_SKIP_SMUDGE to '1' in the workflow environment without overrides (O-43)"
            ),
            Self::CheckoutWithoutLfsOptOut(line) => write!(
                f,
                "line {line}: actions/checkout requires its own lfs: false (O-43)"
            ),
        }
    }
}
