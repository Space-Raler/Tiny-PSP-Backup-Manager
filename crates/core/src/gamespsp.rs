// SPDX-License-Identifier: GPL-3.0-only

//! Finds, copies and converts PSP games. Conversion uses maxcso and chdman.

use crate::config::contents::PspFormat;
use anyhow::{Context, Result, bail};
use std::{
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Debug, Clone)]
pub struct GamePsp {
    pub name: String,
    pub info: String,
    pub size: u64,
    pub path: Option<PathBuf>,
}

pub fn is_image(path: &Path) -> bool {
    matches!(extension(path).as_str(), "iso" | "cso" | "zso" | "dax" | "chd")
}

/// Whether adding this file with this preference would need a conversion
pub fn differs(path: &Path, format: PspFormat) -> bool {
    is_image(path) && extension(path) != format.extension()
}

fn run(program: &str, command: &mut Command) -> Result<()> {
    let output = command
        .output()
        .with_context(|| format!("Could not run {program}. Is it installed?"))?;
    if !output.status.success() {
        bail!("{program} failed: {}", String::from_utf8_lossy(&output.stderr));
    }
    Ok(())
}

/// Converts through a temporary ISO
fn convert(src: &Path, dest: &Path, format: PspFormat, work: &Path) -> Result<()> {
    let mut iso = src.to_path_buf();
    if extension(src) != "iso" {
        iso = work.join("temp.iso");
        if extension(src) == "chd" {
            let mut chdman = Command::new("chdman");
            chdman.args(["extractdvd", "-i"]).arg(src).arg("-o").arg(&iso);
            run("chdman", &mut chdman)?;
        } else {
            let mut maxcso = Command::new("maxcso");
            maxcso.arg("--decompress").arg(src).arg("-o").arg(&iso);
            run("maxcso", &mut maxcso)?;
        }
    }

    let out = work.join(format!("out.{}", format.extension()));
    match format {
        PspFormat::Iso => fs::rename(&iso, &out)?,
        PspFormat::Chd => {
            let mut chdman = Command::new("chdman");
            chdman.args(["createdvd", "-hs", "2048", "-i"]).arg(&iso).arg("-o").arg(&out);
            run("chdman", &mut chdman)?;
        }
        PspFormat::Cso | PspFormat::Zso => {
            let kind = if format == PspFormat::Cso { "--format=cso1" } else { "--format=zso" };
            let mut maxcso = Command::new("maxcso");
            maxcso.arg(kind).arg(&iso).arg("-o").arg(&out);
            run("maxcso", &mut maxcso)?;
        }
    }
    if fs::metadata(&out)?.len() > u64::from(u32::MAX) {
        bail!("The result is too big for a FAT32 Memory Stick");
    }
    fs::rename(out, dest)?;
    Ok(())
}

/// Puts one of your disc images in the ISO folder, converting it if a format is given.
/// The original file is never changed.
pub fn add(src: &Path, sd: &Path, format: Option<PspFormat>) -> Result<String> {
    if !is_image(src) {
        bail!("Only .iso, .cso, .zso, .dax and .chd files can be added");
    }
    let format = format.filter(|&f| differs(src, f));
    if format.is_none() && fs::metadata(src)?.len() > u64::from(u32::MAX) {
        bail!("The file is too big for a FAT32 Memory Stick");
    }
    let folder = sd.join("ISO");
    fs::create_dir_all(&folder)?;
    let mut name = src.file_stem().context("The file has no name")?.to_os_string();
    name.push(format!(
        ".{}",
        format.map_or_else(|| extension(src), |f| f.extension().to_string())
    ));
    let dest = folder.join(name);
    if dest.exists() {
        bail!("{} is already on the Memory Stick", dest.display());
    }

    if let Some(format) = format {
        // removed again when it goes out of scope
        let work = tempfile::tempdir_in(&folder)?;
        convert(src, &dest, format, work.path())?;
        return Ok(format!("Converted to {}", dest.display()));
    }

    let part = dest.with_extension("part");
    if let Err(e) = fs::copy(src, &part).and_then(|_| fs::rename(&part, &dest)) {
        let _ = fs::remove_file(&part);
        return Err(e.into());
    }
    Ok(format!("Copied to {}", dest.display()))
}

pub fn scan(root: &Path) -> Vec<GamePsp> {
    let mut games = Vec::new();
    images(&root.join("ISO"), 1, &mut games);

    for entry in fs::read_dir(root.join("PSP/GAME")).into_iter().flatten().flatten() {
        let dir = entry.path();
        let eboot = dir.join("EBOOT.PBP");
        if !eboot.is_file() {
            continue;
        }
        games.push(GamePsp {
            name: pbp_title(&eboot).unwrap_or_else(|| file_name(&dir)),
            info: format!("PSP/GAME/{}", file_name(&dir)),
            size: dir_size(&dir),
            path: Some(dir),
        });
    }

    games.sort_by_key(|g| g.name.to_lowercase());
    games
}

fn images(dir: &Path, depth: u8, games: &mut Vec<GamePsp>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_dir() {
            if depth > 0 {
                images(&path, depth - 1, games);
            }
            continue;
        }
        let file = file_name(&path);
        let ext = extension(&path);
        // skip macOS metadata files
        if file.starts_with("._") || !is_image(&path) {
            continue;
        }
        let title = if ext == "iso" { iso_title(&path) } else { None };
        games.push(GamePsp {
            name: title.unwrap_or_else(|| file.clone()),
            info: format!("{}, {file}", ext.to_ascii_uppercase()),
            size: meta.len(),
            path: Some(path),
        });
    }
}

fn extension(path: &Path) -> String {
    path.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn dir_size(path: &Path) -> u64 {
    fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() => dir_size(&e.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

fn read_vec(file: &mut File, offset: u64, len: usize) -> Option<Vec<u8>> {
    // Refuse silly sizes from damaged files
    if len > 1 << 20 {
        return None;
    }
    let mut buf = vec![0; len];
    file.seek(SeekFrom::Start(offset)).ok()?;
    file.read_exact(&mut buf).ok()?;
    Some(buf)
}

fn u16_at(data: &[u8], at: usize) -> Option<usize> {
    let bytes = data.get(at..at.checked_add(2)?)?;
    Some(usize::from(u16::from_le_bytes(bytes.try_into().ok()?)))
}

fn u32_at(data: &[u8], at: usize) -> Option<usize> {
    let bytes = data.get(at..at.checked_add(4)?)?;
    usize::try_from(u32::from_le_bytes(bytes.try_into().ok()?)).ok()
}

/// The TITLE entry of a PARAM.SFO
fn sfo_title(sfo: &[u8]) -> Option<String> {
    if sfo.get(..4)? != b"\0PSF" {
        return None;
    }
    let (keys, data) = (u32_at(sfo, 8)?, u32_at(sfo, 12)?);
    for i in 0..u32_at(sfo, 16)?.min(256) {
        let entry = 20 + i * 16;
        let key = sfo.get(keys.checked_add(u16_at(sfo, entry)?)?..)?;
        if key.starts_with(b"TITLE\0") {
            let start = data.checked_add(u32_at(sfo, entry + 12)?)?;
            let value = sfo.get(start..start.checked_add(u32_at(sfo, entry + 4)?)?)?;
            let title = String::from_utf8_lossy(value)
                .trim_end_matches('\0')
                .trim()
                .to_string();
            return (!title.is_empty()).then_some(title);
        }
    }
    None
}

fn pbp_title(path: &Path) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let header = read_vec(&mut file, 0, 16)?;
    if header.get(..4)? != b"\0PBP" {
        return None;
    }
    let start = u32_at(&header, 8)?;
    let end = u32_at(&header, 12)?;
    sfo_title(&read_vec(&mut file, start as u64, end.checked_sub(start)?)?)
}

/// Finds a name in an ISO9660 directory and returns its offset and size
fn iso_entry(dir: &[u8], name: &str) -> Option<(u64, usize)> {
    let mut at = 0;
    while at < dir.len() {
        let len = usize::from(dir[at]);
        if len == 0 {
            // records don't cross sectors
            at = (at / 2048 + 1) * 2048;
            continue;
        }
        let record = dir.get(at..at + len)?;
        let name_len = usize::from(*record.get(32)?);
        let found = record.get(33..33 + name_len)?;
        let found = found.split(|&b| b == b';').next()?;
        if found.eq_ignore_ascii_case(name.as_bytes()) {
            return Some((u32_at(record, 2)? as u64 * 2048, u32_at(record, 10)?));
        }
        at += len;
    }
    None
}

/// Title from PSP_GAME/PARAM.SFO inside a disc image
fn iso_title(path: &Path) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let volume = read_vec(&mut file, 16 * 2048, 2048)?;
    if volume.get(1..6)? != b"CD001" {
        return None;
    }
    // the root directory record is at byte 156
    let root_at = u32_at(&volume, 158)? as u64 * 2048;
    let root = read_vec(&mut file, root_at, u32_at(&volume, 166)?)?;
    let (game_at, game_len) = iso_entry(&root, "PSP_GAME")?;
    let game = read_vec(&mut file, game_at, game_len)?;
    let (sfo_at, sfo_len) = iso_entry(&game, "PARAM.SFO")?;
    sfo_title(&read_vec(&mut file, sfo_at, sfo_len)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sfo() -> Vec<u8> {
        let mut s = b"\0PSF".to_vec();
        for n in [0x101u32, 36, 44, 1] {
            s.extend(n.to_le_bytes());
        }
        s.extend(0u16.to_le_bytes());
        s.extend(0x0204u16.to_le_bytes());
        for n in [3u32, 4, 0] {
            s.extend(n.to_le_bytes());
        }
        s.extend(b"TITLE\0\0\0Hi\0\0");
        s
    }

    #[test]
    fn reads_titles_and_lists_games() {
        assert_eq!(sfo_title(&sfo()).as_deref(), Some("Hi"));

        let root = std::env::temp_dir().join(format!("psp-{}", std::process::id()));
        fs::create_dir_all(root.join("ISO")).unwrap();
        fs::create_dir_all(root.join("PSP/GAME/demo")).unwrap();
        fs::write(root.join("ISO/Zed.cso"), [0; 4]).unwrap();
        let mut pbp = b"\0PBP\0\0\x01\0".to_vec();
        pbp.extend(16u32.to_le_bytes());
        pbp.extend((16 + sfo().len() as u32).to_le_bytes());
        pbp.extend(sfo());
        fs::write(root.join("PSP/GAME/demo/EBOOT.PBP"), pbp).unwrap();

        let names: Vec<_> = scan(&root).into_iter().map(|g| g.name).collect();
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(names, ["Hi", "Zed.cso"]);
    }
}
