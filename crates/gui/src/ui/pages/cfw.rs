// SPDX-License-Identifier: GPL-3.0-only

use crate::{
    message::Message,
    state::AppState,
    ui::components::{
        my_button::{MyButtonKind, my_button},
        my_group::my_group,
    },
};
use iced::{
    Element, Length, padding,
    widget::{column, row, scrollable, text},
};
use lucide_icons::Icon;
use backup_core::cfw::{CfwStatus, SdReport};

const GUIDE_URL: &str = "https://www.pspunk.com/psp-cfw/";

const INSTALL: &[&str] = &[
    "Check System Settings > System Information on the PSP. You need official firmware 6.60 or 6.61, so update first if it is older. Remove permanent PRO or LME firmware with Chronoswitch.",
    "Connect the PSP or Memory Stick to this computer, select it in this app, then press \"Download files to Memory Stick\".",
    "Wait for the success message, then safely eject the Memory Stick.",
    "On the PSP, open Game > Memory Stick, run FasterARK and wait until it returns to the home menu.",
    "Press SELECT. A menu with ARK text at the top right means CFW is running. It is lost on power off until you make it permanent.",
];

const PERMANENT: &[&str] = &[
    "With ARK running, open Game and start cIPL Flasher.",
    "Press X or O to install, then wait for it to finish.",
];

const UPDATE: &[&str] = &[
    "Press the download button, which puts the updater in PSP/GAME.",
    "Safely eject, open Game on the PSP and run ARK Update. It may say it is downgrading, which is expected.",
    "When it finishes, press Square to delete the updater, then press SELECT to check that ARK-5 is shown.",
];

fn walkthrough(steps: &'static [&'static str], step: Option<usize>, second: bool) -> Element<'static, Message> {
    let go = move |to| Message::CfwStep(second, to);
    let Some(step) = step else {
        return my_button()
            .label("Start step-by-step guide")
            .icon(Icon::ListChecks)
            .on_press(go(Some(0)))
            .into();
    };
    let step = step.min(steps.len() - 1);
    let back = my_button().label("Back");
    let back = if step > 0 {
        back.on_press(go(Some(step - 1)))
    } else {
        back
    };
    let last = step + 1 == steps.len();
    let next = my_button()
        .label(if last { "Finish" } else { "Done, next step" })
        .kind(MyButtonKind::Primary)
        .on_press(go((!last).then_some(step + 1)));

    column![
        text!("Step {} of {}", step + 1, steps.len()).size(16),
        text(steps[step]),
        row![back, next].spacing(5),
    ]
    .spacing(10)
    .into()
}

fn download(state: &AppState, label: &'static str, update: bool) -> Element<'static, Message> {
    let ready = state.config.mount_point().is_some() && !state.cfw.busy;
    let button = my_button()
        .label(if state.cfw.busy { "Downloading..." } else { label })
        .icon(Icon::Download)
        .kind(MyButtonKind::Primary);
    if ready {
        button.on_press(Message::InstallArk(update)).into()
    } else {
        button.into()
    }
}

fn check(report: Option<&SdReport>) -> Element<'_, Message> {
    let Some(report) = report else {
        return text("Select your Memory Stick to check it for custom firmware.").into();
    };
    let verdict = match report.status {
        CfwStatus::Installed => "✔ ARK files are on this Memory Stick.",
        CfwStatus::Prepared => "CFW installer or plugin files found, but no ARK savedata folder.",
        CfwStatus::NotFound => "No custom firmware files on this Memory Stick.",
    };

    column![
        text(verdict).size(16),
        (!report.found.is_empty()).then(|| text!("Found: {}", report.found.join(", "))),
        (!report.looks_like_psp_stick).then_some(text(
            "⚠ There is no PSP folder here. Make sure this is your PSP Memory Stick."
        )),
        text("This only checks files. To confirm CFW is running, press SELECT on the PSP's home menu and look for the ARK menu."),
    ]
    .spacing(6)
    .into()
}

pub fn cfw(state: &AppState) -> Element<'_, Message> {
    let select = state.config.mount_point().is_none().then(|| {
        my_button()
            .label("Select Memory Stick")
            .icon(Icon::HardDrive)
            .on_press(Message::PickMountPoint)
    });
    let install = column![
        select,
        download(state, "Download files to Memory Stick", false),
        walkthrough(INSTALL, state.cfw.step, false),
    ]
    .spacing(10);

    let update = column![download(state, "Download update to Memory Stick", true)]
        .extend(UPDATE.iter().enumerate().map(|(i, s)| text!("{}. {s}", i + 1).into()))
        .spacing(8);

    scrollable(
        column![
            row![
                text("ARK-5 steps, summarised from pspunk. ARK-5 is still in development."),
                my_button()
                    .label("Guide")
                    .icon(Icon::BookOpen)
                    .on_press(Message::Open(GUIDE_URL.into())),
            ]
            .spacing(10),
            my_group("CFW check", check(state.cfw.report.as_ref())).icon(Icon::SearchCheck),
            my_group("1. Install ARK-5", install).icon(Icon::Route),
            my_group("2. Make it permanent", walkthrough(PERMANENT, state.cfw.permanent_step, true))
                .icon(Icon::ListChecks),
            my_group("Already on ARK-4?", update).icon(Icon::RefreshCw),
        ]
        .spacing(10)
        .padding(padding::all(10).right(20))
        .width(Length::Fill),
    )
    .into()
}
