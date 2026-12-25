// SPDX-License-Identifier: GPL-3.0-only

use crate::{
    config::message::ConfigMessage, ui::pages::Page,
};
use std::{ffi::OsString, path::PathBuf, sync::Arc};
use backup_core::{
    cfw::SdReport,
    config::Config,
    drive_info::DriveInfoState,
    gamebrew::{Details, Entry, Kind, Outcome},
    gamespsp::GamePsp,
    themes::{Source, Theme},
};

#[derive(Debug, Clone)]
pub enum Message {
    Config(ConfigMessage),

    NoOp,
    NavigateTo(Page),
    PickMountPoint,
    MountPointPicked(PathBuf),
    Refresh,
    CloseNotification(usize),
    GotConfig(Config),
    GotGames(Vec<GamePsp>),
    GotSdReport(SdReport),
    GotDrive(DriveInfoState),
    Open(OsString),
    CloseModal,
    AskDelete(PathBuf),
    Delete(PathBuf),
    Deleted(Result<(), String>),
    FileDropped(PathBuf),

    PickGameFiles,
    AddGameFiles(Vec<PathBuf>),
    AnswerAdd(bool),
    CancelAdd,
    ConvertGameFile(PathBuf),
    GameFilesDone(Vec<Result<String, String>>),

    InstallArk(bool),
    /// (finalize walkthrough, page or closed)
    CfwStep(bool, Option<usize>),
    CfwFilesDone(Result<String, String>),

    RefreshGamebrew(Kind),
    GotGamebrew(Kind, Result<Arc<[Entry]>, String>),
    SearchGamebrew(Kind, String),
    GamebrewPage(Kind, usize),
    GotGamebrewDetails(Kind, String, Details),
    InstallGamebrew(Kind, Entry),
    GamebrewInstalled(Kind, Result<Outcome, String>),
    PickHomebrewFiles(Kind),
    InstallHomebrewFiles(Kind, Vec<PathBuf>),
    HomebrewFilesDone(Vec<Result<Outcome, String>>),
    ToggleSteps(String),
    ToggleArchiveItem(usize),
    /// true extracts everything
    ExtractArchive(bool),
    CancelArchive,

    SetThemeSource(Source),
    RefreshThemes,
    GotThemes(Result<Arc<[Theme]>, String>),
    GotInstalledThemes(Vec<PathBuf>),
    SearchThemes(String),
    ThemesPage(usize),
    InstallTheme(Theme),
    PickThemes,
    AddThemes(Vec<PathBuf>),
    ThemeInstalled(Result<String, String>),
    ThemesDone(Vec<Result<String, String>>),
}
