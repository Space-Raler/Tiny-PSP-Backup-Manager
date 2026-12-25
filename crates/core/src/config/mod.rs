// SPDX-FileCopyrightText: 2026 Manuel Quarneti <mq1@ik.me>
// SPDX-License-Identifier: GPL-3.0-only

use crate::config::contents::{ConfigContents, OnAdd, PspFormat, ThemePreference};
use anyhow::Result;
use std::{
    fs,
    path::{Path, PathBuf},
};

pub mod contents;

#[derive(Debug, Clone)]
pub struct Config {
    path: PathBuf,
    contents: ConfigContents,
}

impl Config {
    pub fn load(data_dir: &'static Path) -> Self {
        let path = data_dir.join("config.json");

        let res = (|| {
            let s = fs::read_to_string(&path)?;
            let mut contents = serde_json::from_str::<ConfigContents>(&s)?;

            // invalidate mount point if it doesn't exist anymore
            if let Some(mount_point) = &contents.mount_point
                && (mount_point.as_os_str().is_empty() || fs::read_dir(mount_point).is_err())
            {
                contents.mount_point = None;
            }

            Ok::<_, anyhow::Error>(contents)
        })();

        let contents = res.unwrap_or_default();

        Self { path, contents }
    }

    pub fn write(&self) -> Result<()> {
        let s = serde_json::to_string_pretty(&self.contents)?;
        fs::write(&self.path, s)?;

        Ok(())
    }
}

impl Config {
    pub fn mount_point(&self) -> Option<&Path> {
        self.contents.mount_point.as_deref()
    }

    pub fn set_mount_point(&mut self, mount_point: impl Into<PathBuf>) {
        self.contents.mount_point = Some(mount_point.into());
    }

    pub fn theme_preference(&self) -> ThemePreference {
        self.contents.theme_preference
    }

    pub fn set_theme_preference(&mut self, value: ThemePreference) {
        self.contents.theme_preference = value;
    }

    pub fn psp_format(&self) -> PspFormat {
        self.contents.psp_format
    }

    pub fn set_psp_format(&mut self, value: PspFormat) {
        self.contents.psp_format = value;
    }

    pub fn psp_on_add(&self) -> OnAdd {
        self.contents.psp_on_add
    }

    pub fn set_psp_on_add(&mut self, value: OnAdd) {
        self.contents.psp_on_add = value;
    }
}
