// SPDX-License-Identifier: GPL-3.0-only

use crate::{
    config::{message::ConfigMessage, update::update_config},
    message::Message,
    notifications::notification::Notification,
    state::{AppState, Remote},
    ui::{dialogs, pages::Page},
};
use iced::Task;
use backup_core::{
    config::contents::OnAdd,
    gamebrew::{Kind, Outcome},
};

impl AppState {
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Config(message) => {
                if let ConfigMessage::Written(Err(e)) = &message {
                    self.notifications.push(Notification::error(e));
                }

                update_config(&mut self.config, message).map(Message::Config)
            }
            Message::NoOp => Task::none(),
            Message::NavigateTo(page) => self.navigate_to_task(page),
            Message::PickMountPoint => {
                dialogs::init_file_dialog_task().then(dialogs::make_pick_mount_point_dialog_task)
            }
            Message::MountPointPicked(path) => Task::batch([
                update_config(&mut self.config, ConfigMessage::SetMountPoint(path))
                    .map(Message::Config),
                self.refresh_all_task(),
            ]),
            Message::CloseNotification(idx) => {
                self.notifications.close(idx);
                Task::none()
            }
            Message::Refresh => self.refresh_all_task(),
            Message::GotConfig(config) => {
                self.config = config;
                self.refresh_all_task()
            }
            Message::GotGames(games) => {
                self.gamespsp = games;
                Task::none()
            }
            Message::GotSdReport(report) => {
                self.cfw.report = Some(report);
                Task::none()
            }
            Message::GotDrive(drive) => {
                self.drive = drive;
                Task::none()
            }
            Message::Open(url) => {
                if let Err(e) = open::that(url) {
                    self.notifications.push(Notification::error(e));
                }

                Task::none()
            }
            Message::CloseModal => {
                self.delete_path = None;
                Task::none()
            }
            Message::AskDelete(path) => {
                self.delete_path = Some(path);
                Task::none()
            }
            Message::Delete(path) => self.delete_dir_task(path),
            Message::Deleted(res) => {
                if let Err(e) = res {
                    self.notifications.push(Notification::error(e));
                }

                self.refresh_all_task()
            }
            Message::PickHomebrewFiles(kind) => dialogs::init_file_dialog_task()
                .then(move |base| dialogs::make_pick_homebrew_dialog_task(base, kind)),
            Message::InstallHomebrewFiles(kind, paths) => {
                self.install_homebrew_files_task(kind, paths)
            }
            Message::HomebrewFilesDone(results) => {
                self.handle_outcomes(results);
                self.refresh_all_task()
            }
            Message::ToggleSteps(slug) => {
                self.open_steps = (self.open_steps.as_ref() != Some(&slug)).then_some(slug);
                Task::none()
            }
            Message::ToggleArchiveItem(i) => {
                if let Some(at) = self.archive_picked.iter().position(|&p| p == i) {
                    self.archive_picked.remove(at);
                } else {
                    self.archive_picked.push(i);
                }
                Task::none()
            }
            Message::ExtractArchive(all) => self.extract_archive_task(all),
            Message::CancelArchive => {
                self.archive_queue.pop_front();
                self.archive_picked.clear();
                Task::none()
            }
            Message::SetThemeSource(source) => {
                self.themes.source = source;
                Task::none()
            }
            Message::RefreshThemes => self.load_themes_task(true),
            Message::GotThemes(res) => {
                self.themes.list = match res {
                    Ok(list) => Remote::Loaded(list),
                    Err(e) => Remote::Errored(e),
                };
                Task::none()
            }
            Message::GotInstalledThemes(installed) => {
                self.themes.installed = installed;
                Task::none()
            }
            Message::SearchThemes(term) => {
                self.themes.search = term;
                self.themes.page = 0;
                Task::none()
            }
            Message::ThemesPage(page) => {
                self.themes.page = page;
                Task::none()
            }
            Message::InstallTheme(theme) => self.install_theme_task(theme),
            Message::PickThemes => {
                dialogs::init_file_dialog_task().then(dialogs::make_pick_themes_dialog_task)
            }
            Message::AddThemes(paths) => self.add_themes_task(paths),
            Message::ThemeInstalled(res) => {
                self.themes.busy = false;
                self.update(Message::ThemesDone(vec![res]))
            }
            Message::ThemesDone(results) => {
                for res in results {
                    self.notifications.push(match res {
                        Ok(msg) => Notification::success(msg),
                        Err(e) => Notification::error(e),
                    });
                }
                Task::batch([self.scan_themes_task(), self.get_drive_info_task()])
            }
            Message::CfwStep(permanent, step) => {
                if permanent {
                    self.cfw.permanent_step = step;
                } else {
                    self.cfw.step = step;
                }
                Task::none()
            }
            Message::InstallArk(update) => {
                self.cfw.step = None;
                self.install_ark_task(update)
            }
            Message::CfwFilesDone(res) => {
                self.cfw.busy = false;
                if res.is_ok() {
                    self.cfw.step = Some(0);
                }
                self.notifications.push(match res {
                    Ok(msg) => Notification::success(msg),
                    Err(e) => Notification::error(e),
                });
                Task::batch([self.refresh_sd_report(), self.get_drive_info_task()])
            }
            Message::RefreshGamebrew(kind) => self.load_gamebrew_task(kind, true),
            Message::GotGamebrew(kind, res) => {
                self.brew_mut(kind).list = match res {
                    Ok(entries) => Remote::Loaded(entries),
                    Err(e) => Remote::Errored(e),
                };
                self.gamebrew_details_task(kind)
            }
            Message::SearchGamebrew(kind, term) => {
                let brew = self.brew_mut(kind);
                brew.search = term.to_lowercase();
                brew.page = 0;
                self.gamebrew_details_task(kind)
            }
            Message::GamebrewPage(kind, page) => {
                self.brew_mut(kind).page = page;
                self.gamebrew_details_task(kind)
            }
            Message::GotGamebrewDetails(kind, slug, details) => {
                self.brew_mut(kind).details.insert(slug, details);
                Task::none()
            }
            Message::InstallGamebrew(kind, entry) => self.install_gamebrew_task(kind, entry),
            Message::GamebrewInstalled(kind, res) => {
                self.brew_mut(kind).installing = false;
                self.handle_outcomes(vec![res]);
                self.refresh_all_task()
            }
            Message::FileDropped(path) => match self.current_page {
                Page::Games => self.update(Message::AddGameFiles(vec![path])),
                Page::Themes => self.add_themes_task(vec![path]),
                Page::Gamebrew => self.install_homebrew_files_task(Kind::Homebrew, vec![path]),
                Page::Plugins => self.install_homebrew_files_task(Kind::Plugin, vec![path]),
                _ => Task::none(),
            },
            Message::PickGameFiles => dialogs::init_file_dialog_task().then(dialogs::make_pick_psp_games_dialog_task),
            Message::AddGameFiles(paths) => {
                let format = self.config.psp_format();
                match self.config.psp_on_add() {
                    OnAdd::Ask
                        if paths
                            .iter()
                            .any(|p| backup_core::gamespsp::differs(p, format)) =>
                    {
                        self.pending_adds.extend(paths);
                        Task::none()
                    }
                    OnAdd::Convert => self.add_games_task(paths, Some(format)),
                    _ => self.add_games_task(paths, None),
                }
            }
            Message::AnswerAdd(convert) => {
                if self.games_busy {
                    return Task::none();
                }
                let paths = std::mem::take(&mut self.pending_adds);
                let format = convert.then(|| self.config.psp_format());
                self.add_games_task(paths, format)
            }
            Message::CancelAdd => {
                self.pending_adds.clear();
                Task::none()
            }
            Message::ConvertGameFile(path) => {
                let format = self.config.psp_format();
                self.add_games_task(vec![path], Some(format))
            }
            Message::GameFilesDone(results) => {
                self.games_busy = false;
                for res in results {
                    self.notifications.push(match res {
                        Ok(msg) => Notification::success(msg),
                        Err(e) => Notification::error(e),
                    });
                }
                self.refresh_all_task()
            }
        }
    }

    /// Reports finished installs and queues archives that need a choice
    fn handle_outcomes(&mut self, results: Vec<Result<Outcome, String>>) {
        for res in results {
            match res {
                Ok(Outcome::Installed(done)) => {
                    if !done.plugins.is_empty() && !done.key.is_empty() {
                        self.installed_prx.insert(done.key.clone(), done.plugins);
                        self.open_steps = Some(done.key);
                    }
                    self.notifications
                        .push(Notification::success(done.message));
                }
                Ok(Outcome::Choose(choice)) => self.archive_queue.push_back(choice),
                Err(e) => self.notifications.push(Notification::error(e)),
            }
        }
    }
}
