//! The Models page: downloads, installed models and popular ones to install.

use super::{chat::mode_icon, icon_button};
use crate::{
    app::{App, Message},
    catalog::{self, Choice, FAMILIES, Family, Fit, Size},
    chat::Models,
    downloads::Download,
    ollama::{Model, bytes, short_name},
    prompt::Mode,
    theme::{self, Icon},
};
use iced::{
    Center, Element, Fill,
    widget::{Column, button, column, container, progress_bar, row, space, text},
};
use std::path::Path;

pub fn view(app: &App) -> Element<'_, Message> {
    let mut page = column![
        column![
            text("Models").size(24).font(theme::BOLD),
            text(this_computer(app)).size(13).color(theme::MUTED),
        ]
        .spacing(6),
    ]
    .spacing(28);

    if !app.downloads.is_empty() {
        let list = app.downloads.iter().map(downloading);
        page = page.push(section("Downloading", None, Column::with_children(list)));
    }
    page = page.push(section("Installed", None, installed(app)));

    let tabs = row(Mode::ALL.map(|mode| {
        button(
            row![mode_icon(mode).size(13.0), text(label(mode)).size(14)]
                .spacing(8)
                .align_y(Center),
        )
        .padding([8, 14])
        .style(theme::sidebar_row(app.category == mode))
        .on_press(Message::ShowModels(mode))
        .into()
    }))
    .spacing(6);
    page = page.push(section(
        "Get more models",
        Some(
            "Click a version to install it. q4_K_M is the best choice for most laptops. \
             q5_K_M and q8_0 are a little more exact, but bigger and slower.",
        ),
        column![tabs],
    ));

    // Without the RAM there is no advice, so everything is in the first list.
    let total = app.ram.map_or(u64::MAX, |r| r.total);
    let good = families(app, total, true);
    let bad = families(app, total, false);
    if !good.is_empty() {
        page = page.push(section(
            "Recommended",
            Some("These fit in your RAM and leave room for other apps."),
            Column::with_children(good),
        ));
    }
    if !bad.is_empty() {
        page = page.push(section(
            "Not recommended",
            Some("These are too big for this computer. They can be very slow or not start at all."),
            Column::with_children(bad),
        ));
    }
    super::chat::scroll(
        container(container(page.padding(iced::padding::bottom(32))).max_width(820))
            .center_x(Fill)
            .padding([0, 24])
            .into(),
    )
}

/// What the modes are called here.
fn label(mode: Mode) -> &'static str {
    match mode {
        Mode::Normal => "Chat",
        Mode::Code => "Code",
        Mode::Education => "Education",
    }
}

fn this_computer(app: &App) -> String {
    match app.ram {
        Some(ram) => format!(
            "This computer has {} of RAM. {} is free right now.",
            bytes(ram.total),
            bytes(ram.free)
        ),
        None => "The size of this computer's RAM is not known.".to_owned(),
    }
}

fn section<'a>(
    title: &'a str,
    help: Option<&'a str>,
    content: Column<'a, Message>,
) -> Element<'a, Message> {
    column![
        column![text(title).size(16).font(theme::BOLD)]
            .push(help.map(|h| text(h).size(13).color(theme::MUTED)))
            .spacing(4),
        content.spacing(10),
    ]
    .spacing(12)
    .into()
}

fn card<'a>(content: impl Into<Element<'a, Message>>) -> container::Container<'a, Message> {
    container(content)
        .width(Fill)
        .padding(16)
        .style(theme::outlined(theme::SIDEBAR, theme::LINE, 14.0))
}

fn downloading(download: &Download) -> Element<'_, Message> {
    let mut facts = vec![download.step.clone()];
    if download.done > 0 {
        facts.push(format!(
            "{} of {}",
            bytes(download.done),
            bytes(download.total)
        ));
    }
    if let Some(speed) = download.speed.filter(|_| download.step == "Downloading") {
        facts.push(if speed == 0 {
            "waiting for the internet".to_owned()
        } else {
            format!("{:.1} MB/s", speed as f64 / 1e6)
        });
    }
    let words = column![
        row![
            text(short_name(&download.tag)).size(14).font(theme::BOLD),
            space().width(Fill),
            text(download.percent()).size(13).color(theme::LIGHT),
        ],
        progress_bar(0.0..=1.0, download.progress())
            .girth(6)
            .style(theme::progress),
        text(facts.join("  ·  ")).size(12).color(theme::MUTED),
    ]
    .spacing(8)
    .width(Fill);
    let cancel = button(text("Cancel").size(13))
        .padding([7, 12])
        .style(theme::outline)
        .on_press(Message::CancelDownload(download.number));
    card(row![words, cancel].spacing(18).align_y(Center)).into()
}

fn installed(app: &App) -> Column<'_, Message> {
    let hint = |label| column![text(label).size(13).color(theme::MUTED)];
    match &app.models {
        Models::Unknown | Models::Starting => hint("Starting Ollama…"),
        Models::Offline => hint("Your models are shown here when Ollama is running."),
        Models::Ready(models) if models.is_empty() => hint(
            "No models yet. Pick one below, the recommended ones fit in your RAM.",
        )
        .push(hidden_models(app).then(|| {
            text(
                "Did you install models before? They may belong to Ollama's system \
                         service. Close this app, run this in a terminal and open the app again: \
                         sudo systemctl enable --now ollama",
            )
            .size(13)
            .color(theme::MUTED)
        })),
        Models::Ready(models) => Column::with_children(models.iter().map(|m| on_disk(app, m))),
    }
}

/// Ollama's installer can set up a service with its own user and its own folder for models. An
/// Ollama that this app started doesn't see them.
fn hidden_models(app: &App) -> bool {
    app.server.is_some() && Path::new("/usr/share/ollama/.ollama/models").exists()
}

fn on_disk<'a>(app: &'a App, model: &'a Model) -> Element<'a, Message> {
    let needs = bytes(catalog::ram_needed(model.size));
    let facts = format!(
        "{}  ·  needs {needs} RAM  ·  {}",
        bytes(model.size),
        model.name
    );
    let delete = icon_button(Icon::Trash).on_press_maybe(
        (!app.is_busy_with(&model.name)).then(|| Message::AskDeleteModel(model.clone())),
    );
    card(
        row![
            mode_icon(catalog::category(&model.name))
                .size(16.0)
                .color(theme::MUTED),
            column![
                text(short_name(&model.name)).size(14).font(theme::BOLD),
                text(facts).size(12).color(theme::MUTED),
            ]
            .spacing(4)
            .width(Fill),
            delete,
        ]
        .spacing(14)
        .align_y(Center),
    )
    .padding(iced::padding::vertical(10).left(16).right(10))
    .into()
}

/// The models of the open category that fit, or the ones that don't.
fn families(app: &App, total: u64, fitting: bool) -> Vec<Element<'_, Message>> {
    let shown = |choice: &&Choice| (catalog::fit(choice.ram(), total) == Fit::Good) == fitting;
    let in_category = FAMILIES.iter().filter(|f| f.category == app.category);
    in_category
        .filter_map(|family| {
            let sizes: Vec<_> = family
                .sizes
                .iter()
                .filter_map(|size| {
                    let choices: Vec<_> = size.options.iter().filter(shown).collect();
                    (!choices.is_empty()).then(|| size_row(app, size, choices, total))
                })
                .collect();
            (!sizes.is_empty()).then(|| family_card(family, sizes))
        })
        .collect()
}

fn family_card<'a>(family: &'a Family, sizes: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    card(
        column![
            column![
                text(&family.name).size(15).font(theme::BOLD),
                text(&family.about).size(13).color(theme::MUTED),
            ]
            .spacing(3),
            Column::with_children(sizes).spacing(8),
        ]
        .spacing(12),
    )
    .into()
}

fn size_row<'a>(
    app: &'a App,
    size: &'a Size,
    choices: Vec<&'a Choice>,
    total: u64,
) -> Element<'a, Message> {
    let empty = 3usize.saturating_sub(choices.len());
    let mut line = row![text(&size.size).size(14).font(theme::BOLD).width(44)]
        .spacing(8)
        .align_y(Center);
    for choice in choices {
        line = line.push(version(app, size, choice, total));
    }
    // Every row has the same columns.
    for _ in 0..empty {
        line = line.push(space().width(Fill));
    }
    line.into()
}

/// One version of a model. A click installs it.
fn version<'a>(
    app: &'a App,
    size: &'a Size,
    choice: &'a Choice,
    total: u64,
) -> Element<'a, Message> {
    let installed = choice.installed(size, app.models()).is_some();
    let download = app.download(&choice.tag);
    let state: Element<'_, Message> = match download {
        Some(download) => text(download.percent()).size(12).into(),
        None if installed => Icon::Check.size(13.0).into(),
        None => Icon::Download.size(13.0).into(),
    };
    let reason = match catalog::fit(choice.ram(), total) {
        Fit::Good => None,
        Fit::Tight(left) => Some(format!("Leaves only {} free", bytes(left))),
        Fit::TooBig => Some(format!("More than your {}", bytes(total))),
    };
    let status = if installed {
        "Installed".to_owned()
    } else {
        format!("{} download", bytes(choice.bytes()))
    };
    let small = |label: String| text(label).size(12);
    let words = column![
        row![
            text(&choice.quant).size(13).font(theme::BOLD),
            space().width(Fill),
            state
        ]
        .align_y(Center),
        small(status).color(theme::MUTED),
        small(format!("{} RAM", bytes(choice.ram()))).color(theme::LIGHT),
    ]
    .push(reason.map(|r| small(r).color(theme::RED)))
    .spacing(4);
    let ready = matches!(app.models, Models::Ready(_)) && !installed && download.is_none();
    button(words)
        .width(Fill)
        .padding([10, 12])
        .style(theme::outline)
        .on_press_maybe(ready.then(|| Message::Install(choice.tag.clone())))
        .into()
}
