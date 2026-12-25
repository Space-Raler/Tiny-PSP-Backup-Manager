// SPDX-FileCopyrightText: 2026 Manuel Quarneti <mq1@ik.me>
// SPDX-License-Identifier: GPL-3.0-only

use anyhow::{Result, bail};

const USER_AGENT: &str = concat!(
    "TinyPSPBackupManager/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/space-raler)"
);

// in seconds
pub mod timeout {
    pub const GENERIC_DOWNLOAD: u64 = 300;
    pub const GENERIC_API: u64 = 30;
}

pub fn get_bytes(uri: &str, timeout: u64) -> Result<Vec<u8>> {
    let resp = minreq::get(uri)
        .with_header("User-Agent", USER_AGENT)
        .with_timeout(timeout)
        .send()?;

    if resp.status_code >= 400 {
        bail!("error downloading {}: {}", uri, resp.status_code);
    }

    let bytes = resp.into_bytes();
    Ok(bytes)
}

/// Like `get_bytes`, also naming the page the link is on, which some download hosts require
pub fn get_bytes_from(uri: &str, page: &str, timeout: u64) -> Result<Vec<u8>> {
    let resp = minreq::get(uri)
        .with_header("User-Agent", USER_AGENT)
        .with_header("Referer", page)
        .with_timeout(timeout)
        .send()?;

    if resp.status_code >= 400 {
        bail!("error downloading {}: {}", uri, resp.status_code);
    }

    Ok(resp.into_bytes())
}

pub fn get_string(uri: &str, timeout: u64) -> Result<String> {
    let bytes = get_bytes(uri, timeout)?;
    let s = String::from_utf8(bytes)?;

    Ok(s)
}
