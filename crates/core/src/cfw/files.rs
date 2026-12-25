// SPDX-License-Identifier: GPL-3.0-only

//! Downloads ARK and places it on the Memory Stick

use crate::util::http::{get_bytes, timeout};
use anyhow::{Context, Result, bail};
use std::{
    fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
};
use zip::ZipArchive;

type Staged = Vec<(PathBuf, Vec<u8>)>;

fn write(sd: &Path, staged: Staged) -> Result<usize> {
    let count = staged.len();
    for (path, data) in staged {
        let dest = sd.join(path);
        fs::create_dir_all(dest.parent().context("invalid path")?)?;
        fs::write(&dest, data).with_context(|| format!("writing {}", dest.display()))?;
    }
    Ok(count)
}

fn fetch(url: &str) -> Result<Vec<u8>> {
    get_bytes(url, timeout::GENERIC_DOWNLOAD)
}

const ARK: &str = "https://github.com/PSP-Arkfive/FasterARK/releases/download/latest/";

/// Where a zip entry goes on the Memory Stick, or None to skip it
fn ark_path(name: &Path) -> Option<PathBuf> {
    let parts: Vec<_> = name.components().collect();
    let find = |wanted: &str| {
        parts
            .iter()
            .position(|c| c.as_os_str().eq_ignore_ascii_case(wanted))
    };
    if let Some(at) = find("PSP") {
        return Some(parts[at..].iter().collect());
    }
    let at = find("UPDATE")?;
    Some(Path::new("PSP/GAME").join(parts[at..].iter().collect::<PathBuf>()))
}

fn unpack_ark(bytes: Vec<u8>) -> Result<Staged> {
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    let mut out = Staged::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        if !entry.is_file() {
            continue;
        }
        let name = entry.enclosed_name().context("unsafe path in zip")?;
        if let Some(dest) = ark_path(&name) {
            let mut data = Vec::new();
            entry.read_to_end(&mut data)?;
            out.push((dest, data));
        }
    }
    if out.is_empty() {
        bail!("the download has no PSP files, so nothing was written");
    }
    Ok(out)
}

/// Downloads FasterARK, or the ARK-4 update, onto the Memory Stick
pub fn install_ark(sd: &Path, update: bool) -> Result<String> {
    let file = if update {
        "ARK_UPDATE.zip"
    } else {
        "FasterARK_psp_full.zip"
    };
    let count = write(sd, unpack_ark(fetch(&format!("{ARK}{file}"))?)?)?;
    Ok(format!("Copied {count} ARK files to the Memory Stick"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::{ZipWriter, write::SimpleFileOptions};

    fn zip(names: &[&str]) -> Vec<u8> {
        let mut w = ZipWriter::new(Cursor::new(Vec::new()));
        for name in names {
            w.start_file(*name, SimpleFileOptions::default()).unwrap();
            w.write_all(b"data").unwrap();
        }
        w.finish().unwrap().into_inner()
    }

    #[test]
    fn places_ark_files() {
        let out = unpack_ark(zip(&["x/PSP/GAME/a/EBOOT.PBP", "readme.txt"])).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].0, Path::new("PSP/GAME/a/EBOOT.PBP"));
        let out = unpack_ark(zip(&["UPDATE/EBOOT.PBP"])).unwrap();
        assert_eq!(out[0].0, Path::new("PSP/GAME/UPDATE/EBOOT.PBP"));
    }

    #[test]
    fn rejects_zip_paths_outside_the_card() {
        assert!(unpack_ark(zip(&["../PSP/evil"])).is_err());
    }
}
