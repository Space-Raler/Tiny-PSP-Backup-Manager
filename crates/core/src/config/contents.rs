// SPDX-FileCopyrightText: 2026 Manuel Quarneti <mq1@ik.me>
// SPDX-License-Identifier: GPL-3.0-only

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use strum_macros::{EnumIter, IntoStaticStr};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct ConfigContents {
    pub(super) mount_point: Option<PathBuf>,
    pub(super) theme_preference: ThemePreference,
    pub(super) psp_format: PspFormat,
    pub(super) psp_on_add: OnAdd,
}

impl Default for ConfigContents {
    fn default() -> Self {
        Self {
            mount_point: None,
            theme_preference: ThemePreference::default(),
            psp_format: PspFormat::default(),
            psp_on_add: OnAdd::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum PspFormat {
    #[default]
    Iso,
    Cso,
    Zso,
    Chd,
}

impl PspFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Iso => "iso",
            Self::Cso => "cso",
            Self::Zso => "zso",
            Self::Chd => "chd",
        }
    }
}

/// What to do with a game that isn't in the preferred format
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum OnAdd {
    #[default]
    Ask,
    Convert,
    Keep,
}

#[derive(
    Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default, EnumIter, IntoStaticStr,
)]
#[serde(rename_all = "lowercase")]
pub enum ThemePreference {
    #[default]
    System,
    Light,
    Dark,
}
