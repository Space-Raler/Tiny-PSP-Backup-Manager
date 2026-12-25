// SPDX-License-Identifier: GPL-3.0-only

//! CTF themes from <https://www.pspunk.com/psp-ctf-themes/>, plus your own.
//! CTF themes need the CXMB plugin, PTF themes work without it.

use crate::util::http::{get_bytes, get_string, timeout};
use anyhow::{Context, Result, bail};
use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

pub const LIST_URL: &str = "https://www.pspunk.com/psp-ctf-themes/";
const MAX_PAGES: usize = 50;

/// Only opened in the browser: the site blocks automated requests
pub const PSP_ORG_TR_URL: &str = "https://psp.org.tr/themes";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Source {
    #[default]
    Pspunk,
    PspOrgTr,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Theme {
    pub name: String,
    pub url: String,
    pub file_name: String,
}

fn is_theme(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("ctf") || e.eq_ignore_ascii_case("ptf"))
}

/// Drops characters a FAT card can't store
fn safe_name(name: &str) -> String {
    name.replace("%20", " ")
        .chars()
        .map(|c| if r#"\/:*?"<>|"#.contains(c) || c.is_control() { '_' } else { c })
        .collect()
}

/// Returns the themes of one page and the number of the last page it links to
fn parse_page(html: &str) -> (Vec<Theme>, usize) {
    let links = Selector::parse("a[href]").expect("valid selector");
    let mut themes = Vec::new();
    let mut pages = 1;

    for a in Html::parse_document(html).select(&links) {
        let Some(href) = a.value().attr("href") else {
            continue;
        };

        if let Some((_, rest)) = href.split_once("/psp-ctf-themes/")
            && let Ok(n) = rest.trim_end_matches('/').parse::<usize>()
        {
            pages = pages.max(n.min(MAX_PAGES));
        }

        let file = href.rsplit('/').next().unwrap_or_default();
        if !href.starts_with("http") || !is_theme(Path::new(file)) {
            continue;
        }
        let file_name = safe_name(file);
        let text = a.text().collect::<String>();
        let name = match text.trim() {
            "" => file_name.clone(),
            t => t.to_owned(),
        };
        themes.push(Theme {
            name,
            url: href.replace(' ', "%20"),
            file_name,
        });
    }
    (themes, pages)
}

fn download_list() -> Result<Vec<Theme>> {
    let (mut themes, pages) = parse_page(&get_string(LIST_URL, timeout::GENERIC_API)?);
    for page in 2..=pages {
        let url = format!("{LIST_URL}{page}/");
        themes.extend(parse_page(&get_string(&url, timeout::GENERIC_API)?).0);
    }
    let mut seen = std::collections::HashSet::new();
    themes.retain(|t| seen.insert(t.url.clone()));
    if themes.is_empty() {
        bail!("no themes found, pspunk may have changed its layout");
    }
    Ok(themes)
}

/// The list from every page, cached for a day
pub fn load_list(data_dir: &Path, force_refresh: bool) -> Result<Vec<Theme>> {
    let cache = data_dir.join("pspunk-themes.json");
    let cached = || -> Result<Vec<Theme>> { Ok(serde_json::from_slice(&fs::read(&cache)?)?) };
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

    download_list()
        .inspect(|list| {
            // a failed cache write only costs a download next time
            if let Ok(json) = serde_json::to_vec(list) {
                let _ = fs::write(&cache, json);
            }
        })
        // an old list is better than none
        .or_else(|e| cached().map_err(|_| e))
}

fn theme_dir(sd: &Path) -> PathBuf {
    sd.join("PSP").join("THEME")
}

fn write_theme(sd: &Path, file_name: &str, bytes: &[u8]) -> Result<()> {
    let dir = theme_dir(sd);
    fs::create_dir_all(&dir)?;
    // a partial copy must never look like a theme
    let part = dir.join(format!("{file_name}.part"));
    let res = fs::write(&part, bytes).and_then(|()| fs::rename(&part, dir.join(file_name)));
    if res.is_err() {
        let _ = fs::remove_file(&part);
    }
    Ok(res?)
}

pub fn install(sd: &Path, theme: &Theme) -> Result<String> {
    let bytes = get_bytes(&theme.url, timeout::GENERIC_DOWNLOAD)?;
    if bytes.is_empty() || bytes.trim_ascii_start().starts_with(b"<") {
        bail!("the server did not send a theme file for {}", theme.name);
    }
    write_theme(sd, &theme.file_name, &bytes)?;
    Ok(format!("Installed theme {}", theme.name))
}

/// Copies a theme from your computer to the card
pub fn add(sd: &Path, source: &Path) -> Result<String> {
    if !is_theme(source) {
        bail!("{} is not a .ctf or .ptf theme", source.display());
    }
    let file_name = safe_name(&source.file_name().context("no file name")?.to_string_lossy());
    write_theme(sd, &file_name, &fs::read(source)?)?;
    Ok(format!("Added theme {file_name}"))
}

/// Theme files already on the card, sorted by name
pub fn installed(sd: &Path) -> Vec<PathBuf> {
    let mut files = fs::read_dir(theme_dir(sd))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && is_theme(p))
        .collect::<Vec<_>>();
    files.sort();
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_themes_and_page_count() {
        let (themes, pages) = parse_page(
            r#"<a href="https://www.pspunk.com/files/theme/ctf/Blue_Flame.660 Fix.ctf"><em>Blue Flame</em></a>
               <a href="https://www.pspunk.com/psp-ctf-themes/18/">18</a>
               <a href="https://www.pspunk.com/psp-cxmb/">CXMB</a>"#,
        );
        assert_eq!(pages, 18);
        assert_eq!(themes.len(), 1);
        assert_eq!(themes[0].name, "Blue Flame");
        assert_eq!(themes[0].file_name, "Blue_Flame.660 Fix.ctf");
        assert!(themes[0].url.ends_with("660%20Fix.ctf"));
    }

    #[test]
    fn adds_only_themes() {
        let card = tempfile::tempdir().unwrap();
        let src = tempfile::tempdir().unwrap();
        fs::write(src.path().join("mine.CTF"), "x").unwrap();
        fs::write(src.path().join("notes.txt"), "x").unwrap();
        add(card.path(), &src.path().join("mine.CTF")).unwrap();
        assert!(add(card.path(), &src.path().join("notes.txt")).is_err());
        assert_eq!(installed(card.path()), [theme_dir(card.path()).join("mine.CTF")]);
    }
}
