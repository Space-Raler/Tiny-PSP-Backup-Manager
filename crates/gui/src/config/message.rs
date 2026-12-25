// SPDX-FileCopyrightText: 2026 Manuel Quarneti <mq1@ik.me>
// SPDX-License-Identifier: GPL-3.0-only

use std::path::PathBuf;
use backup_core::config::contents::{OnAdd, PspFormat, ThemePreference};

#[derive(Debug, Clone)]
pub enum ConfigMessage {
    SetMountPoint(PathBuf),
    SetThemePreference(ThemePreference),
    SetPspFormat(PspFormat),
    SetPspOnAdd(OnAdd),
    Written(Result<(), String>),
}
