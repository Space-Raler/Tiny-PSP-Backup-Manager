// SPDX-FileCopyrightText: 2026 Manuel Quarneti <mq1@ik.me>
// SPDX-License-Identifier: GPL-3.0-only

use crate::config::message::ConfigMessage;
use iced::Task;
use smol::unblock;
use backup_core::config::Config;

fn write(config: &Config) -> Task<ConfigMessage> {
    let config = config.clone();

    Task::perform(
        unblock(move || config.write().map_err(|e| e.to_string())),
        ConfigMessage::Written,
    )
}

pub fn update_config(config: &mut Config, message: ConfigMessage) -> Task<ConfigMessage> {
    match message {
        ConfigMessage::SetMountPoint(path) => {
            config.set_mount_point(path);
            write(config)
        }
        ConfigMessage::SetThemePreference(pref) => {
            config.set_theme_preference(pref);
            write(config)
        }
        ConfigMessage::SetPspFormat(format) => {
            config.set_psp_format(format);
            write(config)
        }
        ConfigMessage::SetPspOnAdd(on_add) => {
            config.set_psp_on_add(on_add);
            write(config)
        }
        ConfigMessage::Written(_) => Task::none(), // handled in State::update
    }
}
