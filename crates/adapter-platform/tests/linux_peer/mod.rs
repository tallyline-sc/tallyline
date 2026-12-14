// SPDX-FileCopyrightText: 2026 Lucas Greuloch
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounded local peer for Linux credential transport tests.

use std::io::BufReader;
use std::os::unix::net::{UnixListener, UnixStream};
use std::time::Duration;

use tokio::task::JoinHandle;

pub(super) type Error = Box<dyn std::error::Error + Send + Sync>;

/// Accepts one connection without blocking the runtime that closes the client.
pub(super) fn spawn(
    listener: UnixListener,
    timeout: Duration,
    serve: impl FnOnce(BufReader<UnixStream>) -> Result<(), Error> + Send + 'static,
) -> JoinHandle<Result<(), Error>> {
    tokio::spawn(async move {
        let stream = tokio::time::timeout(timeout, accept(listener)).await??;
        stream.set_read_timeout(Some(timeout))?;
        stream.set_write_timeout(Some(timeout))?;
        tokio::task::spawn_blocking(move || serve(BufReader::new(stream))).await?
    })
}

async fn accept(listener: UnixListener) -> std::io::Result<UnixStream> {
    listener.set_nonblocking(true)?;
    let listener = tokio::net::UnixListener::from_std(listener)?;
    let (stream, _) = listener.accept().await?;
    let stream = stream.into_std()?;
    stream.set_nonblocking(false)?;
    Ok(stream)
}
