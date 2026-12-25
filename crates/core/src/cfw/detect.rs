// SPDX-License-Identifier: GPL-3.0-only

use std::{fs, path::Path};

/// A permanent install lives in the console, so a Memory Stick can only show traces of CFW
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CfwStatus {
    /// The ARK savedata folder is there
    Installed,
    /// Only installer or plugin files are there
    Prepared,
    NotFound,
}

#[derive(Debug, Clone)]
pub struct SdReport {
    pub status: CfwStatus,
    pub found: Vec<String>,
    /// A console creates a PSP folder on its Memory Stick
    pub looks_like_psp_stick: bool,
}

/// Folder names in `dir` matching the test, ignoring case
fn folders(sd: &Path, dir: &str, wanted: impl Fn(&str) -> bool) -> Vec<String> {
    fs::read_dir(sd.join(dir))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| wanted(&name.to_ascii_uppercase()))
        .map(|name| format!("{dir}/{name}"))
        .collect()
}

pub fn detect(sd: &Path) -> SdReport {
    let savedata = folders(sd, "PSP/SAVEDATA", |n| n.starts_with("ARK_"));
    let installers = folders(sd, "PSP/GAME", |n| {
        n.contains("ARK") || n.contains("CIPL") || n == "UPDATE"
    });
    let plugins = sd.join("SEPLUGINS").is_dir();

    let status = if !savedata.is_empty() {
        CfwStatus::Installed
    } else if !installers.is_empty() || plugins {
        CfwStatus::Prepared
    } else {
        CfwStatus::NotFound
    };

    let mut found: Vec<_> = savedata.into_iter().chain(installers).collect();
    if plugins {
        found.push("SEPLUGINS".to_string());
    }

    SdReport {
        status,
        found,
        looks_like_psp_stick: sd.join("PSP").is_dir(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_installer_files_from_ark_savedata() {
        let sd = tempfile::tempdir().unwrap();
        assert_eq!(detect(sd.path()).status, CfwStatus::NotFound);

        fs::create_dir_all(sd.path().join("PSP/GAME/FasterARK")).unwrap();
        assert_eq!(detect(sd.path()).status, CfwStatus::Prepared);

        fs::create_dir_all(sd.path().join("PSP/SAVEDATA/ARK_01234")).unwrap();
        assert_eq!(detect(sd.path()).status, CfwStatus::Installed);
    }
}
