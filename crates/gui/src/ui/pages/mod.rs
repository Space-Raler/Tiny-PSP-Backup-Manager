// SPDX-FileCopyrightText: 2026 Manuel Quarneti <mq1@ik.me>
// SPDX-License-Identifier: GPL-3.0-only

pub mod about;
pub mod cfw;
pub mod errored;
pub mod gamebrew;
pub mod games;
pub mod loading;
pub mod no_drive;
pub mod themes;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Games,
    Gamebrew,
    Plugins,
    Themes,
    Cfw,
    Settings,
    About,
}

impl Page {
    pub fn as_str(self) -> &'static str {
        match self {
            Page::Games => "Games",
            Page::Gamebrew => "PSP Homebrew",
            Page::Plugins => "Plugins",
            Page::Themes => "Themes",
            Page::Cfw => "CFW Setup",
            Page::Settings => "Settings",
            Page::About => "About",
        }
    }
}
