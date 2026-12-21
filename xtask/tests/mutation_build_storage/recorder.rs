// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Per-invocation compiler arguments for the mutation CLI fixture.

use std::env;
use std::fs::File;
use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, ExitCode};

fn record(directory: &Path, arguments: &str) -> io::Result<()> {
    let mut slot = 0_u64;
    loop {
        match File::create_new(directory.join(format!("{slot}.args"))) {
            Ok(mut file) => return file.write_all(arguments.as_bytes()),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => slot += 1,
            Err(error) => return Err(error),
        }
    }
}

fn main() -> io::Result<ExitCode> {
    let mut args = env::args_os().skip(1);
    let compiler = args
        .next()
        .ok_or_else(|| io::Error::other("missing compiler"))?;
    let arguments: Vec<_> = args.collect();
    if let Some(directory) = env::var_os("MUTATION_PROBE_COMPILERS") {
        let text = arguments
            .iter()
            .map(|arg| arg.to_string_lossy())
            .collect::<Vec<_>>()
            .join("\n");
        record(Path::new(&directory), &text)?;
    }
    let status = Command::new(compiler).args(arguments).status()?;
    let code = status.code().and_then(|code| u8::try_from(code).ok());
    Ok(ExitCode::from(code.unwrap_or(1)))
}
