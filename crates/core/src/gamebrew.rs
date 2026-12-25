// SPDX-License-Identifier: GPL-3.0-only

//! PSP homebrew and plugins from <https://www.gamebrew.org>

use crate::util::{
    http::{get_bytes, get_bytes_from, get_string, timeout},
    search::make_search_term,
};
use anyhow::{Context, Result, bail};
use scraper::{ElementRef, Html, Selector};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Cursor, Read},
    path::{Component, Path, PathBuf},
    sync::Arc,
    time::Duration,
};

const BASE: &str = "https://www.gamebrew.org";
pub const LIST_URL: &str = 
    "https://www.gamebrew.org/wiki/List_of_PSP_homebrew_applications";
pub const PLUGINS_URL: &str = "https://www.gamebrew.org/wiki/List_of_PSP_plugins";
const DOWNLOAD_PREFIX: &str = "https://dlhb.gamebrew.org/";

/// Which list an entry or file belongs to, and so where it gets installed
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Homebrew,
    Plugin,
}

impl Kind {
    pub fn list_url(self) -> &'static str {
        match self {
            Kind::Homebrew => LIST_URL,
            Kind::Plugin => PLUGINS_URL,
        }
    }

    fn cache_name(self) -> &'static str {
        match self {
            Kind::Homebrew => "gamebrew-psp",
            Kind::Plugin => "gamebrew-psp-plugins",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Entry {
    pub title: String,
    pub page_url: String,
    pub description: String,
    pub category: String,
    pub version: String,
    pub author: String,
}

impl Entry {
    /// Safe to use as a file or folder name
    pub fn slug(&self) -> String {
        let last = self.page_url.rsplit('/').next().unwrap_or_default();
        last.chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect()
    }

    pub fn matches_search(&self, lowercase_term: &str) -> bool {
        make_search_term(&[&self.title, &self.author, &self.category]).contains(lowercase_term)
    }
}

/// What an entry's own page adds to the list
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Details {
    pub icon: Option<PathBuf>,
    pub download_url: Option<String>,
    /// The "Installation" section of the entry's page
    #[serde(default)]
    pub instructions: String,
}

/// The text under the page's "Installation" heading, empty if there is none
pub fn parse_instructions(html: &str) -> String {
    let mut inside = false;
    let mut lines = Vec::new();
    for el in Html::parse_document(html).select(&selector("h2, h3, p, li, pre")) {
        match el.value().name() {
            name @ ("h2" | "h3") => {
                let title = text_of(el).to_ascii_lowercase();
                if title.contains("install") {
                    inside = true;
                } else if name == "h2" {
                    inside = false;
                }
            }
            "pre" if inside => lines.push(el.text().collect::<String>().trim().to_owned()),
            "li" if inside => lines.push(format!("• {}", text_of(el))),
            _ if inside => lines.push(text_of(el)),
            _ => {}
        }
    }
    lines.retain(|l| !l.is_empty());
    lines.join("\n")
}

fn selector(css: &str) -> Selector {
    Selector::parse(css).expect("valid selector")
}

fn text_of(el: ElementRef<'_>) -> String {
    el.text()
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn absolute(url: &str) -> String {
    if url.starts_with('/') {
        format!("{BASE}{url}")
    } else {
        url.to_owned()
    }
}

/// Columns: Title, Description, Version, Author(s), Updated
pub fn parse_list(html: &str) -> Vec<Entry> {
    let (cells, link) = (selector("td"), selector("a[href]"));
    let mut category = String::new();
    let mut entries = Vec::new();

    for el in Html::parse_document(html).select(&selector("h2, h3, tr")) {
        if el.value().name() != "tr" {
            category = text_of(el).replace("[edit]", "").trim().to_owned();
            continue;
        }
        let tds = el.select(&cells).collect::<Vec<_>>();
        if tds.len() < 4 {
            continue;
        }
        let Some(href) = tds[0]
            .select(&link)
            .filter_map(|a| a.value().attr("href"))
            .find(|href| href.starts_with("/wiki/") || href.starts_with(&format!("{BASE}/wiki/")))
        else {
            continue;
        };
        entries.push(Entry {
            title: text_of(tds[0]),
            page_url: absolute(href),
            description: text_of(tds[1]),
            category: category.clone(),
            version: text_of(tds[2]),
            author: text_of(tds[3]),
        });
    }
    entries
}

/// GameBrew sometimes gives only the file name of the preview image
fn image_url(url: &str) -> String {
    if url.starts_with('/') || url.contains("://") {
        absolute(url)
    } else {
        format!("{BASE}/thumb.php?f={url}&width=260")
    }
}

/// Returns the icon URL and the download URL of an entry page
pub fn parse_page(html: &str) -> (Option<String>, Option<String>) {
    let doc = Html::parse_document(html);
    let icon = doc
        .select(&selector("meta[property='og:image']"))
        .filter_map(|m| m.value().attr("content"))
        .map(image_url)
        .find(|url| !url.contains("Gb-logo"));
    let download = doc
        .select(&selector("a[href]"))
        .filter_map(|a| a.value().attr("href"))
        .find(|href| href.starts_with(DOWNLOAD_PREFIX))
        .map(str::to_owned);
    (icon, download)
}

/// The list, cached for a day
pub fn load_list(data_dir: &Path, kind: Kind, force_refresh: bool) -> Result<Vec<Entry>> {
    let cache = data_dir.join(format!("{}.json", kind.cache_name()));
    let cached = || -> Result<Vec<Entry>> { Ok(serde_json::from_slice(&fs::read(&cache)?)?) };
    let fresh = fs::metadata(&cache)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age < Duration::from_hours(24));
    if fresh
        && !force_refresh
        && let Ok(list) = cached()
    {
        return Ok(list);
    }

    let downloaded = get_string(kind.list_url(), timeout::GENERIC_API).and_then(|html| {
        let mut list = parse_list(&html);
        // the plugin list has no sections
        if kind == Kind::Plugin {
            list.iter_mut().for_each(|e| e.category.clear());
        }
        if list.is_empty() {
            bail!("nothing found on the page, gamebrew may have changed its layout");
        }
        fs::write(&cache, serde_json::to_vec(&list)?)?;
        Ok(list)
    });
    // an old list is better than none
    downloaded.or_else(|e| cached().map_err(|_| e))
}

/// Icon and download link of one entry, cached on disk
pub fn load_details(data_dir: &Path, kind: Kind, entry: &Entry) -> Result<Details> {
    let dir = data_dir.join(kind.cache_name());
    let meta = dir.join(format!("{}.json", entry.slug()));
    if let Ok(bytes) = fs::read(&meta) {
        return Ok(serde_json::from_slice(&bytes)?);
    }

    let html = get_string(&entry.page_url, timeout::GENERIC_API)?;
    let (icon_url, download_url) = parse_page(&html);
    let instructions = parse_instructions(&html);
    fs::create_dir_all(&dir)?;
    let mut complete = true;
    let icon = icon_url.and_then(|url| match get_bytes(&url, timeout::GENERIC_API) {
        Ok(bytes) => {
            // the GUI picks its decoder by extension
            let path = dir.join(format!("{}.{}", entry.slug(), image_extension(&bytes)?));
            complete = fs::write(&path, bytes).is_ok();
            complete.then_some(path)
        }
        Err(_) => {
            complete = false;
            None
        }
    });
    let details = Details {
        icon,
        download_url,
        instructions,
    };
    if complete {
        fs::write(meta, serde_json::to_vec(&details)?)?;
    }
    Ok(details)
}

/// `None` for formats the GUI can't show
fn image_extension(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => Some("png"),
        [0xFF, 0xD8, 0xFF, ..] => Some("jpg"),
        [b'G', b'I', b'F', b'8', ..] => Some("gif"),
        _ => None,
    }
}

fn extension(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn is_safe(path: &Path) -> bool {
    path.components().all(|c| matches!(c, Component::Normal(_)))
}

fn is_eboot(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("EBOOT.PBP"))
}

/// Whether a folder is the firmware 1.50 build of an app
fn is_for_150(dir: &Path) -> bool {
    dir.components().any(|c| {
        let name = c.as_os_str().to_string_lossy().to_ascii_lowercase();
        name.contains("1.50") || matches!(name.as_str(), "150" | "1.5" | "game150")
    })
}

/// Decides where each archive file goes on the Memory Stick:
/// every folder holding an EBOOT.PBP becomes /PSP/GAME/<folder>
fn place(files: Vec<(PathBuf, Vec<u8>)>, slug: &str) -> Vec<(PathBuf, Vec<u8>)> {
    let mut dirs = files
        .iter()
        .filter(|(p, _)| is_safe(p) && is_eboot(p))
        .filter_map(|(p, _)| p.parent().map(Path::to_path_buf))
        .collect::<Vec<_>>();
    // 1.50 builds don't run on current firmware, skip them if there's a choice
    if dirs.iter().any(|d| !is_for_150(d)) {
        dirs.retain(|d| !is_for_150(d));
    }
    dirs.sort_by_key(|d| (d.components().count(), d.clone()));

    // (folder in the archive, folder name on the card)
    let mut apps: Vec<(PathBuf, String)> = Vec::new();
    for dir in dirs {
        let name = dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .filter(|n| !n.eq_ignore_ascii_case("GAME") && !n.eq_ignore_ascii_case("PSP"))
            .unwrap_or_else(|| slug.to_owned());
        let taken = apps.iter().any(|(other, other_name)| {
            dir.starts_with(other) || other_name.eq_ignore_ascii_case(&name)
        });
        if !taken {
            apps.push((dir, name));
        }
    }

    files
        .into_iter()
        .filter_map(|(path, data)| {
            if !is_safe(&path) {
                return None;
            }
            let dest = apps.iter().find_map(|(dir, name)| {
                let rest = path.strip_prefix(dir).ok()?;
                Some(Path::new("PSP").join("GAME").join(name).join(rest))
            })?;
            Some((dest, data))
        })
        .collect()
}

fn unpack(bytes: Vec<u8>, url: &str) -> Result<Files> {
    let name = url.rsplit('/').next().context("bad download link")?;
    let mut files = Vec::new();
    match extension(Path::new(name)).as_str() {
        "pbp" => files.push((PathBuf::from("EBOOT.PBP"), bytes)),
        "prx" => files.push((PathBuf::from(name), bytes)),
        "zip" => {
            let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
            for i in 0..zip.len() {
                let mut entry = zip.by_index(i)?;
                if entry.is_file() {
                    let path = entry.enclosed_name().context("unsafe path in zip")?;
                    let mut data = Vec::new();
                    entry.read_to_end(&mut data)?;
                    files.push((path, data));
                }
            }
        }
        "7z" => {
            let mut archive = sevenz_rust2::ArchiveReader::new(
                Cursor::new(bytes),
                sevenz_rust2::Password::empty(),
            )?;
            archive.for_each_entries(|entry, reader| {
                let mut data = Vec::new();
                reader.read_to_end(&mut data)?;
                if !entry.is_directory() {
                    files.push((PathBuf::from(entry.name().replace('\\', "/")), data));
                }
                Ok(true)
            })?;
        }
        other => bail!("can't unpack .{other} files, open the page and install it by hand"),
    }
    Ok(files)
}

pub type Files = Vec<(PathBuf, Vec<u8>)>;

fn is_archive(path: &Path) -> bool {
    matches!(extension(path).as_str(), "zip" | "7z")
}

/// Plugins go to /SEPLUGINS, keeping the files that sit next to each .prx
fn place_plugin(files: &[(PathBuf, Vec<u8>)]) -> Files {
    let mut roots = files
        .iter()
        .filter(|(p, _)| is_safe(p) && extension(p) == "prx")
        .filter_map(|(p, _)| p.parent().map(Path::to_path_buf))
        .collect::<Vec<_>>();
    // the shallowest copy wins when an archive has several builds
    roots.sort_by_key(|d| (d.components().count(), d.clone()));

    let mut placed: Files = Vec::new();
    for root in &roots {
        for (path, data) in files {
            // these would overwrite the plugin lists already on the card
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            if !is_safe(path)
                || matches!(
                    name.as_str(),
                    "plugins.txt" | "game.txt" | "vsh.txt" | "pops.txt"
                )
            {
                continue;
            }
            let parts = path.iter().collect::<Vec<_>>();
            let rest = match parts
                .iter()
                .position(|c| c.eq_ignore_ascii_case("seplugins"))
            {
                Some(i) => parts[i + 1..].iter().collect::<PathBuf>(),
                None => match path.strip_prefix(root) {
                    Ok(rest) => rest.to_path_buf(),
                    Err(_) => continue,
                },
            };
            let dest = Path::new("SEPLUGINS").join(rest);
            let taken = placed.iter().any(|(p, _)| {
                p.to_string_lossy()
                    .eq_ignore_ascii_case(&dest.to_string_lossy())
            });
            if !taken {
                placed.push((dest, data.clone()));
            }
        }
    }
    placed
}

fn arrange(files: &[(PathBuf, Vec<u8>)], kind: Kind, slug: &str) -> Files {
    match kind {
        Kind::Homebrew => place(files.to_vec(), slug),
        Kind::Plugin => place_plugin(files),
    }
}

/// The line that switches a plugin on in ARK's SEPLUGINS/PLUGINS.TXT
pub fn plugin_line(path: &str, instructions: &str) -> String {
    let text = instructions.to_ascii_lowercase();
    let runlevel = if text.contains("game.txt") {
        "game"
    } else if text.contains("vsh.txt") {
        "vsh"
    } else if text.contains("pops.txt") {
        "pops"
    } else {
        "game"
    };
    format!("{runlevel}, ms0:/{path}, on")
}

#[derive(Debug, Clone)]
pub struct Installed {
    pub message: String,
    /// entry slug, empty for files you picked yourself
    pub key: String,
    /// .prx files now on the card, like "SEPLUGINS/x.prx"
    pub plugins: Vec<String>,
}

/// An archive that holds other archives, waiting for you to pick
#[derive(Debug, Clone)]
pub struct Choice {
    pub name: String,
    /// What can be picked: the inner archives, then the loose files if any
    pub items: Vec<String>,
    inner: Vec<PathBuf>,
    files: Arc<Files>,
    kind: Kind,
    key: String,
    slug: String,
}

#[derive(Debug, Clone)]
pub enum Outcome {
    Installed(Installed),
    Choose(Choice),
}

fn write_files(
    sd: &Path,
    files: &[(PathBuf, Vec<u8>)],
    kind: Kind,
    key: &str,
    slug: &str,
    name: &str,
) -> Result<Outcome> {
    let placed = arrange(files, kind, slug);
    if placed.is_empty() {
        match kind {
            Kind::Homebrew => bail!("{name} has no EBOOT.PBP, open the page for instructions"),
            Kind::Plugin => bail!("{name} has no .prx plugin, open the page for instructions"),
        }
    }
    let count = placed.len();
    let mut plugins = Vec::new();
    for (path, data) in placed {
        let dest = sd.join(&path);
        fs::create_dir_all(dest.parent().context("invalid path")?)?;
        if kind == Kind::Plugin {
            if extension(&path) == "prx" {
                plugins.push(path.to_string_lossy().replace('\\', "/"));
            } else if dest.exists() {
                // keep your plugin settings
                continue;
            }
        }
        fs::write(dest, data)?;
    }
    let mut message = format!("Installed {name} ({count} files)");
    if !plugins.is_empty() {
        message.push_str(". To enable, add to SEPLUGINS/PLUGINS.TXT:");
        for path in &plugins {
            message.push('\n');
            message.push_str(&plugin_line(path, ""));
        }
        message.push_str("\n(use vsh instead of game for XMB plugins, pops for PS1 games)");
    }
    Ok(Outcome::Installed(Installed {
        message,
        key: key.to_owned(),
        plugins,
    }))
}

/// Asks which to extract if there are archives inside, installs otherwise
fn process(
    sd: &Path,
    files: Files,
    kind: Kind,
    key: &str,
    slug: &str,
    name: &str,
) -> Result<Outcome> {
    let inner = files
        .iter()
        .map(|(p, _)| p)
        .filter(|p| is_safe(p) && is_archive(p))
        .cloned()
        .collect::<Vec<_>>();
    if inner.is_empty() {
        return write_files(sd, &files, kind, key, slug, name);
    }
    let mut items = inner
        .iter()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .collect::<Vec<_>>();
    if !arrange(&files, kind, slug).is_empty() {
        items.push("Files outside the inner archives".to_owned());
    }
    Ok(Outcome::Choose(Choice {
        name: name.to_owned(),
        items,
        inner,
        files: Arc::new(files),
        kind,
        key: key.to_owned(),
        slug: slug.to_owned(),
    }))
}

fn folder_name(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .replace(|c: char| !c.is_ascii_alphanumeric() && c != '-', "_")
}

/// Extracts the picked items of a [`Choice`]. One failing doesn't stop the rest.
pub fn install_choice(sd: &Path, choice: &Choice, picked: &[usize]) -> Vec<Result<Outcome>> {
    picked
        .iter()
        .filter_map(|&i| {
            let Choice {
                files,
                kind,
                key,
                slug,
                name,
                ..
            } = choice;
            let Some(path) = choice.inner.get(i) else {
                return (i < choice.items.len())
                    .then(|| write_files(sd, files, *kind, key, slug, name));
            };
            let (_, data) = files.iter().find(|(p, _)| p == path)?;
            let inner_name = path.file_name()?.to_string_lossy().into_owned();
            Some(
                unpack(data.clone(), &inner_name)
                    .with_context(|| format!("could not extract {inner_name}"))
                    .and_then(|files| {
                        process(sd, files, *kind, key, &folder_name(path), &inner_name)
                    }),
            )
        })
        .collect()
}

pub fn install(data_dir: &Path, sd: &Path, kind: Kind, entry: &Entry) -> Result<Outcome> {
    let url = load_details(data_dir, kind, entry)?
        .download_url
        .context("no download on this page, open it to see where to get it")?;
    let bytes = get_bytes_from(&url, &entry.page_url, timeout::GENERIC_DOWNLOAD).context(
        "if this says 403, download it in your browser, then use \"Install from file\"",
    )?;
    let files = unpack(bytes, &url)?;
    let slug = entry.slug();
    process(sd, files, kind, &slug, &slug, &entry.title)
}

/// Installs a .zip, .7z, .pbp or .prx you downloaded yourself
pub fn install_file(sd: &Path, kind: Kind, file: &Path) -> Result<Outcome> {
    let name = file.file_name().context("no file name")?.to_string_lossy();
    let files = unpack(fs::read(file)?, &name)?;
    process(sd, files, kind, "", &folder_name(file), &name)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = r#"<h3><span>Utilities</span></h3><table>
        <tr><th>Title</th><th>Description</th><th>Version</th><th>Author(s)</th><th>Updated</th></tr>
        <tr><td><a href="/wiki/Apollo_Save_Tool_PSP" title="x">Apollo Save Tool</a></td>
            <td>Saves.</td><td>2.3.2</td><td>bucanero</td><td>2026-05-12</td></tr></table>
        <h3>Music</h3><table><tr><td><a href="/wiki/Beats_PSP">Beats</a></td><td>Sequencer.</td>
            <td>1.0</td><td>someone</td><td>2008-01-01</td></tr></table>"#;

    #[test]
    fn reads_the_list_by_section() {
        let list = parse_list(LIST);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].title, "Apollo Save Tool");
        assert_eq!(list[0].version, "2.3.2");
        assert_eq!(list[0].author, "bucanero");
        assert_eq!(
            list[0].page_url,
            "https://www.gamebrew.org/wiki/Apollo_Save_Tool_PSP"
        );
        assert_eq!(list[1].category, "Music");
    }

    #[test]
    fn reads_icon_and_download() {
        let html = r#"<meta property="og:image" content="apollo.png">
            <a href="https://github.com/x/y">src</a>
            <a href="https://dlhb.gamebrew.org/psphomebrew/apollo.7z">dl</a>"#;
        let (icon, download) = parse_page(html);
        assert_eq!(
            icon.unwrap(),
            "https://www.gamebrew.org/thumb.php?f=apollo.png&width=260"
        );
        assert!(download.unwrap().ends_with("apollo.7z"));
    }

    #[test]
    fn names_icons_by_content() {
        assert_eq!(image_extension(b"\x89PNG\r\n"), Some("png"));
        assert_eq!(image_extension(b"<svg/>"), None);
    }

    fn placed(names: &[&str]) -> Vec<String> {
        let files = names.iter().map(|n| (PathBuf::from(n), vec![])).collect();
        place(files, "app")
            .into_iter()
            .map(|(p, _)| p.to_string_lossy().replace('\\', "/"))
            .collect()
    }

    #[test]
    fn sorts_archive_files_onto_the_card() {
        assert_eq!(placed(&["EBOOT.PBP", "data/x"]), ["PSP/GAME/app/EBOOT.PBP", "PSP/GAME/app/data/x"]);
        assert_eq!(
            placed(&["pkg/PSP/GAME/foo/eboot.pbp", "pkg/readme.txt"]),
            ["PSP/GAME/foo/eboot.pbp"]
        );
        assert_eq!(placed(&["PSP/GAME/EBOOT.PBP"]), ["PSP/GAME/app/EBOOT.PBP"]);
        assert_eq!(
            placed(&["1.50/foo%/EBOOT.PBP", "5xx/foo/EBOOT.PBP"]),
            ["PSP/GAME/foo/EBOOT.PBP"]
        );
        assert!(placed(&["../x/EBOOT.PBP", "notes.txt"]).is_empty());
    }

    fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
        use std::io::Write;
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, data) in entries {
            zip.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    fn install_bytes(sd: &Path, bytes: Vec<u8>, name: &str, kind: Kind) -> Outcome {
        let files = unpack(bytes, name).unwrap();
        process(sd, files, kind, "", "s", name).unwrap()
    }

    #[test]
    fn asks_about_inner_zips_then_extracts_the_picked_ones() {
        let card = tempfile::tempdir().unwrap();
        let a = zip_of(&[("A/EBOOT.PBP", b"a")]);
        let b = zip_of(&[("B/EBOOT.PBP", b"b")]);
        let outer = zip_of(&[("a.zip", &a), ("b.zip", &b), ("readme.txt", b"r")]);
        let Outcome::Choose(choice) = install_bytes(card.path(), outer, "o.zip", Kind::Homebrew)
        else {
            panic!("expected a choice");
        };
        assert_eq!(choice.items, ["a.zip", "b.zip"]);
        assert!(!card.path().join("PSP").exists());

        install_choice(card.path(), &choice, &[1]);
        assert!(card.path().join("PSP/GAME/B/EBOOT.PBP").is_file());
        assert!(!card.path().join("PSP/GAME/A").exists());

        assert_eq!(install_choice(card.path(), &choice, &[0, 1]).len(), 2);
        assert!(card.path().join("PSP/GAME/A/EBOOT.PBP").is_file());
    }

    #[test]
    fn installs_a_plugin_without_touching_your_lists() {
        let card = tempfile::tempdir().unwrap();
        let dir = card.path().join("SEPLUGINS");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("PLUGINS.TXT"), "mine").unwrap();
        let zip = zip_of(&[
            ("pkg/x.prx", b"p"),
            ("pkg/x.ini", b"i"),
            ("pkg/PLUGINS.TXT", b"theirs"),
        ]);
        let Outcome::Installed(done) = install_bytes(card.path(), zip, "x.zip", Kind::Plugin)
        else {
            panic!("expected an install");
        };
        assert_eq!(done.plugins, ["SEPLUGINS/x.prx"]);
        assert!(dir.join("x.ini").is_file());
        assert_eq!(fs::read_to_string(dir.join("PLUGINS.TXT")).unwrap(), "mine");
    }

    #[test]
    fn reads_install_steps() {
        let html = "<h2>Features</h2><p>no</p><div><h2>Installation</h2></div>\
            <p>Copy it.</p><pre>ms0:/seplugins/x.prx 1</pre><h2>Credits</h2><p>no</p>";
        assert_eq!(
            parse_instructions(html),
            "Copy it.\nms0:/seplugins/x.prx 1"
        );
    }

    /// Needs internet: `cargo test -p backup-core live_plugins -- --ignored`
    #[test]
    #[ignore]
    fn live_plugins() {
        let dir = tempfile::tempdir().unwrap();
        let list = load_list(dir.path(), Kind::Plugin, true).unwrap();
        assert!(list.len() > 100, "only {} entries", list.len());
    }

    #[test]
    fn installs_a_zip_and_a_direct_download() {
        let card = tempfile::tempdir().unwrap();
        let bytes = zip_of(&[("Foo/EBOOT.PBP", b"x")]);
        install_bytes(card.path(), bytes, "foo.zip", Kind::Homebrew);
        assert!(card.path().join("PSP/GAME/Foo/EBOOT.PBP").is_file());

        let pbp = unpack(vec![1], "a.pbp").unwrap();
        process(card.path(), pbp, Kind::Homebrew, "", "tool", "a.pbp").unwrap();
        assert!(card.path().join("PSP/GAME/tool/EBOOT.PBP").is_file());
    }

    #[test]
    fn installs_a_downloaded_file() {
        let card = tempfile::tempdir().unwrap();
        let src = tempfile::tempdir().unwrap();
        let file = src.path().join("my tool.PBP");
        fs::write(&file, "x").unwrap();
        install_file(card.path(), Kind::Homebrew, &file).unwrap();
        assert!(card.path().join("PSP/GAME/my_tool/EBOOT.PBP").is_file());
    }

    /// Needs internet: `cargo test -p backup-core live_gamebrew -- --ignored`
    #[test]
    #[ignore]
    fn live_gamebrew() {
        let dir = tempfile::tempdir().unwrap();
        let list = load_list(dir.path(), Kind::Homebrew, true).unwrap();
        assert!(list.len() > 100, "only {} entries", list.len());
        let found = list
            .iter()
            .take(5)
            .map(|e| load_details(dir.path(), Kind::Homebrew, e).unwrap());
        assert!(
            found
                .into_iter()
                .any(|d| d.icon.is_some() && d.download_url.is_some())
        );
    }
}
