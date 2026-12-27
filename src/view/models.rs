//! The Models page: this computer, downloads, installed models and what to install.

use super::{chat::mode_icon, icon_button, info, labelled, pista::hint};
use crate::{
    app::{App, Message},
    buddy::helper::Hint,
    catalog::{self, Choice, FAMILIES, Family, Pick, Shelf, Size},
    chat::Models,
    downloads::Download,
    ollama::{Model, Problem, bytes, short_name},
    prompt::shorten,
    system::{Fit, Room},
    theme::{self, Icon},
};
use iced::{
    Center, Element, Fill,
    widget::{Column, button, column, container, progress_bar, row, space, text, text_input},
};

const LIBRARY: &str = "https://ollama.com/library";

pub fn view(app: &App) -> Element<'_, Message> {
    let mut page = column![title(app), this_computer(app)].spacing(28);

    if !app.downloads.is_empty() {
        let list = app.downloads.iter().map(downloading);
        page = page.push(section("Downloading", None, Column::with_children(list)));
    }
    page = page.push(section(
        "Installed",
        Some("Models on your disk. The chat page has a menu to switch between them."),
        installed(app),
    ));
    page = page.push(section(
        "Get models",
        Some(
            "A model is the brain that answers you. Bigger ones know more but need more memory. \
             Everything is free, and after the download it works without the internet.",
        ),
        get_models(app),
    ));
    super::chat::quiet_scroll(
        container(container(page.padding(iced::padding::bottom(32))).max_width(820))
            .center_x(Fill)
            .padding([0, 24])
            .into(),
    )
}

fn title(app: &App) -> Element<'_, Message> {
    let title = text("Models").size(24).font(theme::BOLD);
    let problem = app.notice.as_ref().map(|n| n.failure.problem);
    let install = (app.setup.is_none() && problem == Some(Problem::NotInstalled)).then(|| {
        labelled(Icon::Download, "Install Ollama first")
            .style(theme::choice(true))
            .on_press(Message::InstallOllama)
    });
    row![title, space().width(Fill)]
        .push(install)
        .align_y(Center)
        .into()
}

fn small<'a>(label: impl text::IntoFragment<'a>) -> text::Text<'a> {
    text(label).size(12)
}

fn section<'a>(
    title: &'a str,
    help: Option<&'a str>,
    content: Column<'a, Message>,
) -> Element<'a, Message> {
    let title = row![text(title).size(16).font(theme::BOLD)]
        .push(help.map(info))
        .spacing(6)
        .align_y(Center);
    column![title, content.spacing(10)].spacing(10).into()
}

fn card<'a>(content: impl Into<Element<'a, Message>>) -> container::Container<'a, Message> {
    container(content)
        .width(Fill)
        .padding(16)
        .style(theme::outlined(theme::sidebar(), theme::line(), 14.0))
}

/// What was found in the computer, with boxes to correct it.
fn this_computer(app: &App) -> Element<'_, Message> {
    let tile = |icon: Icon, name: &'static str, value: String, detail: String| {
        column![
            row![
                icon.size(13.0).color(theme::muted()),
                small(name).color(theme::muted())
            ]
            .spacing(7)
            .align_y(Center),
            text(value).size(14).font(theme::BOLD),
            small(detail).color(theme::muted()),
        ]
        .spacing(4)
        .width(Fill)
    };
    let unknown = || "Not known".to_owned();
    let looking = app.computer.is_none();
    let computer = app.computer.as_ref();
    let typed = app.settings.hardware;
    let room = app.room();

    let ram = tile(
        Icon::Ram,
        "Memory (RAM)",
        room.map_or_else(unknown, |r| bytes(r.ram)),
        match (typed.ram_gb, app.ram) {
            (Some(_), _) => "Typed in by you".to_owned(),
            (None, Some(ram)) => format!("{} free now", bytes(ram.free)),
            (None, None) => "Please type it in".to_owned(),
        },
    );
    let gpu = computer.and_then(|c| c.gpu.as_ref());
    let own = room.is_some_and(|r| r.usable_vram() > 0);
    let graphics = tile(
        Icon::Gpu,
        "Graphics",
        match (room.filter(|_| own), gpu) {
            (Some(room), _) => bytes(room.vram),
            (None, Some(_)) => "Shares the RAM".to_owned(),
            (None, None) if looking => "Looking…".to_owned(),
            (None, None) => "None found".to_owned(),
        },
        gpu.map_or_else(
            || "Models use the processor".to_owned(),
            |g| shorten(&g.name, 34),
        ),
    );
    let cpu = computer.and_then(|c| c.cpu.as_ref());
    let processor = tile(
        Icon::Cpu,
        "Processor",
        cpu.map_or_else(unknown, |c| format!("{} threads", c.threads)),
        cpu.map_or_else(String::new, |c| shorten(&c.name, 34)),
    );
    let disk = computer.and_then(|c| c.disk);
    let disk = tile(
        Icon::Disk,
        "Disk",
        disk.map_or_else(unknown, |d| format!("{} free", bytes(d))),
        "Models are kept here".to_owned(),
    );

    let heading = row![
        text("This computer").size(16).font(theme::BOLD),
        info(
            "Models run fastest inside the memory of a graphics card. Without one they use the \
             normal RAM and the processor, which works too, only slower. The labels on this page \
             are made for these numbers.",
        ),
        space().width(Fill),
        hint(
            app,
            button(small("Not right?"))
                .padding([4, 10])
                .style(theme::link)
                .on_press(Message::EditHardware),
            Hint::new("not_right")
        ),
    ]
    .spacing(6)
    .align_y(Center);
    let ram = hint(app, ram, Hint::new("ram"));
    let about_graphics = if own { "graphics" } else { "shared_graphics" };
    let graphics = hint(app, graphics, Hint::new(about_graphics));
    let processor = hint(app, processor, Hint::new("processor"));
    let disk = hint(app, disk, Hint::new("disk"));
    let mut content = column![row![ram, graphics, processor, disk].spacing(16)].spacing(16);
    if let Some((ram, vram)) = &app.hardware {
        let field = |hint, value, message: fn(String) -> Message| {
            text_input(hint, value)
                .on_input(message)
                .on_submit(Message::SaveHardware)
                .size(13)
                .padding([8, 10])
                .style(theme::input)
        };
        content = content.push(
            column![
                small(if cfg!(windows) {
                    "Type the numbers in GB. Task Manager shows them under Performance. Empty \
                     boxes use what the app found."
                } else {
                    "Type the numbers in GB. Your system's settings show them under About. Empty \
                     boxes use what the app found."
                })
                .color(theme::muted()),
                row![
                    field("RAM, like 16", ram, Message::HardwareRam),
                    field("Graphics memory, like 8, or 0", vram, Message::HardwareVram),
                    button(text("Save").size(13))
                        .padding([8, 14])
                        .style(theme::outline)
                        .on_press(Message::SaveHardware),
                ]
                .spacing(8)
                .align_y(Center),
            ]
            .spacing(8),
        );
    }
    column![heading, card(content)].spacing(10).into()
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
        if speed == 0 {
            facts.push("waiting for the internet".to_owned());
        } else {
            facts.push(format!("{:.1} MB/s", speed as f64 / 1e6));
            facts.extend(download.time_left());
        }
    }
    let words = column![
        row![
            text(short_name(&download.tag)).size(14).font(theme::BOLD),
            space().width(Fill),
            text(download.percent()).size(13).color(theme::light()),
        ],
        progress_bar(0.0..=1.0, download.progress())
            .girth(6)
            .style(theme::progress),
        small(facts.join("  ·  ")).color(theme::muted()),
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
    let hint = |label| column![text(label).size(13).color(theme::muted())];
    match &app.models {
        _ if app.setup.is_some() => hint("Ollama is being installed…"),
        Models::Unknown | Models::Starting => hint("Starting Ollama…"),
        Models::Offline => hint("Your models are shown here when Ollama is running."),
        Models::Ready(models) if models.is_empty() => hint(
            "No models yet. Start with “Best for this computer” below.",
        )
        .push(hidden_models(app).then(|| {
            text(
                "Did you install models before? They may belong to Ollama's system \
                         service. Close this app, run this in a terminal and open the app again: \
                         sudo systemctl enable --now ollama",
            )
            .size(13)
            .color(theme::muted())
        })),
        Models::Ready(models) => Column::with_children(models.iter().map(|m| on_disk(app, m))),
    }
}

/// On Linux, Ollama's installer can set up a service with its own user and its own folder for
/// models. An Ollama that this app started doesn't see them.
fn hidden_models(app: &App) -> bool {
    app.server.is_some() && std::path::Path::new("/usr/share/ollama/.ollama/models").exists()
}

fn on_disk<'a>(app: &'a App, model: &'a Model) -> Element<'a, Message> {
    let needs = catalog::memory_needed(model.size, app.client.context);
    let facts = format!(
        "{}  ·  needs {} of memory  ·  {}",
        bytes(model.size),
        bytes(needs),
        model.name
    );
    let delete = icon_button(Icon::Trash).on_press_maybe(
        (!app.is_busy_with(&model.name)).then(|| Message::AskDeleteModel(model.clone())),
    );
    let delete = hint(app, delete, Hint::new("delete_model"));
    let sees = app.sees(&model.name);
    card(
        row![
            mode_icon(catalog::category(&model.name))
                .size(16.0)
                .color(theme::muted()),
            column![
                row![text(short_name(&model.name)).size(14).font(theme::BOLD)]
                    .push(sees.then(|| Icon::Image.size(12.0).color(theme::muted())))
                    .spacing(8)
                    .align_y(Center),
                small(facts).color(theme::muted()),
            ]
            .spacing(4)
            .width(Fill),
        ]
        .push(app.room().map(|room| badge(app, room.fit(needs))))
        .push(delete)
        .spacing(14)
        .align_y(Center),
    )
    .padding(iced::padding::vertical(10).left(16).right(10))
    .into()
}

fn badge<'a>(app: &App, fit: Fit) -> Element<'a, Message> {
    let badge = super::tip(
        container(small(fit.label()))
            .padding([2, 8])
            .style(theme::badge(fit)),
        fit.explain(),
    );
    hint(app, badge, Hint::fit(fit, fit.explain()))
}

fn get_models(app: &App) -> Column<'_, Message> {
    let search = text_input(
        "Search, or type any model name from ollama.com",
        &app.model_search,
    )
    .on_input(Message::SearchModels)
    .size(14)
    .padding([10, 14])
    .style(theme::input);
    let all = super::tip(
        labelled(Icon::Link, "All models")
            .style(theme::outline)
            .on_press(Message::OpenLink(LIBRARY.to_owned())),
        "Opens ollama.com. Copy the name of a model and type it here.".to_owned(),
    );
    let line = row![
        hint(app, search, Hint::new("model_search")),
        hint(app, all, Hint::new("all_models")),
    ]
    .spacing(8)
    .align_y(Center);
    let words = app.model_search.trim().to_lowercase();
    if !words.is_empty() {
        return found(app, &words, column![line]);
    }

    let tabs = row(Shelf::ALL.map(|shelf| {
        let tab = button(
            row![shelf_icon(shelf).size(13.0), text(shelf.label()).size(14)]
                .spacing(8)
                .align_y(Center),
        )
        .padding([8, 14])
        .style(theme::sidebar_row(app.shelf == shelf))
        .on_press(Message::ShowModels(shelf));
        let about = match shelf {
            Shelf::Chat => "shelf_chat",
            Shelf::Code => "shelf_code",
            Shelf::Education => "shelf_education",
            Shelf::Vision => "shelf_vision",
        };
        hint(app, tab, Hint::new(about))
    }))
    .push(info(match app.shelf {
        Shelf::Chat => "For questions, writing, ideas and translations.",
        Shelf::Code => "Trained on program code. They write, explain and fix it.",
        Shelf::Education => "Good at reasoning step by step, for maths and studying.",
        Shelf::Vision => {
            "These understand pictures. Attach a photo or a screenshot and ask about it. They \
             can also chat."
        }
    }))
    .spacing(6)
    .align_y(Center);
    let mut list = column![line, tabs];

    let context = app.client.context;
    match app.room() {
        Some(room) => {
            let picks = catalog::picks(app.shelf, room, context);
            if picks.is_empty() {
                list = list.push(
                    text(
                        "Nothing here suits this computer well. Small models from another tab may \
                         still work.",
                    )
                    .size(13)
                    .color(theme::muted()),
                );
            } else {
                let picks = picks.into_iter().map(|p| pick_card(app, p, room));
                list = list.push(row(picks).spacing(10));
            }
        }
        None => {
            list = list.push(
                text("Type in your RAM above, then the app can recommend models.")
                    .size(13)
                    .color(theme::muted()),
            );
        }
    }

    let mut on_shelf: Vec<_> = FAMILIES
        .iter()
        // Pictures are also understood by some models from the other tabs.
        .filter(|f| {
            f.category == app.shelf
                || (app.shelf == Shelf::Vision && f.sizes.iter().any(|s| s.vision))
        })
        .collect();
    // What doesn't run well here comes last.
    on_shelf.sort_by_key(|f| best_fit(app, f).is_some_and(|fit| !fit.is_fine()));
    for family in on_shelf {
        list = list.push(family_card(app, family));
    }
    list
}

fn shelf_icon(shelf: Shelf) -> Icon {
    match shelf {
        Shelf::Vision => Icon::Image,
        other => mode_icon(other.mode()),
    }
}

/// The models that match what was typed, and a button for names that are not in the list.
fn found<'a>(app: &'a App, words: &str, mut list: Column<'a, Message>) -> Column<'a, Message> {
    let matches = |family: &&Family| {
        let texts = [&family.name, &family.about];
        let tags = family.sizes.iter().flat_map(|s| &s.options).map(|c| &c.tag);
        words.split_whitespace().all(|word| {
            texts
                .into_iter()
                .chain(tags.clone())
                .any(|t| t.to_lowercase().contains(word))
        })
    };
    let mut nothing = true;
    for family in FAMILIES.iter().filter(matches) {
        nothing = false;
        list = list.push(family_card(app, family));
    }
    let typed = app.model_search.trim();
    if is_model_name(typed) && catalog::find(typed).is_none() {
        let known = app.download(typed).is_some() || app.models().iter().any(|m| m.name == typed);
        let ready = matches!(app.models, Models::Ready(_)) && !known;
        list = list.push(card(
            row![
                column![
                    text(format!("Get “{}”", shorten(typed, 60)))
                        .size(14)
                        .font(theme::BOLD),
                    small(
                        "Looks for exactly this name in Ollama's library. The app can't know its \
                         size before, so check it on the website first."
                    )
                    .color(theme::muted()),
                ]
                .spacing(4)
                .width(Fill),
                labelled(Icon::Download, "Install")
                    .style(theme::outline)
                    .on_press_maybe(ready.then(|| Message::Install(typed.to_owned()))),
            ]
            .spacing(14)
            .align_y(Center),
        ));
    } else if nothing {
        list = list.push(
            text("Nothing found. Try a shorter word.")
                .size(13)
                .color(theme::muted()),
        );
    }
    list
}

/// Names look like `mistral`, `qwen3:4b` or `hf.co/someone/model:Q4_K_M`.
fn is_model_name(text: &str) -> bool {
    text.len() > 1
        && text.starts_with(|c: char| c.is_ascii_alphanumeric())
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-/:".contains(c))
}

/// A recommendation with its install button.
fn pick_card<'a>(app: &'a App, pick: Pick, room: Room) -> Element<'a, Message> {
    let Pick {
        title,
        family,
        size,
        choice,
    } = pick;
    let fit = room.fit(choice.memory(app.client.context));
    let words = column![
        small(title).color(theme::muted()),
        row![
            text(format!("{} {}", family.name, size.size))
                .size(16)
                .font(theme::BOLD),
            badge(app, fit),
        ]
        .spacing(8)
        .align_y(Center),
        text(&family.about).size(13).color(theme::light()),
        space().height(2),
        row![
            install_button(app, size, choice),
            small(format!("{} download", bytes(choice.bytes()))).color(theme::muted()),
        ]
        .spacing(10)
        .align_y(Center),
    ]
    .spacing(7);
    let card = container(words)
        .width(Fill)
        .padding(16)
        .style(theme::outlined(theme::sidebar(), theme::accent(), 14.0));
    hint(app, card, Hint::new("pick"))
}

fn install_button<'a>(app: &'a App, size: &Size, choice: &'a Choice) -> Element<'a, Message> {
    let installed = choice.installed(size, app.models()).is_some();
    let (icon, label) = match app.download(&choice.tag) {
        Some(download) => (Icon::Download, download.percent()),
        None if installed => (Icon::Check, "Installed".to_owned()),
        None => (Icon::Download, "Install".to_owned()),
    };
    let ready =
        matches!(app.models, Models::Ready(_)) && !installed && app.download(&choice.tag).is_none();
    let button = button(
        row![icon.size(12.0), text(label).size(13)]
            .spacing(7)
            .align_y(Center),
    )
    .padding([6, 12])
    .style(theme::outline)
    .on_press_maybe(ready.then(|| Message::Install(choice.tag.clone())));
    let about = if installed { "installed" } else { "install" };
    hint(app, button, Hint::new(about))
}

/// How well the version runs that suits this computer best.
fn best_fit(app: &App, family: &Family) -> Option<Fit> {
    let room = app.room()?;
    let choices = family.sizes.iter().flat_map(|s| &s.options);
    choices
        .map(|c| room.fit(c.memory(app.client.context)))
        .min_by_key(|fit| match fit {
            Fit::Fast => 0,
            Fit::Good => 1,
            Fit::Slow => 2,
            Fit::Tight(_) => 3,
            Fit::TooBig => 4,
        })
}

/// One line for a model. A click shows its versions.
fn family_card<'a>(app: &'a App, family: &'static Family) -> Element<'a, Message> {
    let open = app.family == Some(family.name.as_str());
    let best = best_fit(app, family);
    let sizes: Vec<_> = family.sizes.iter().map(|s| s.size.as_str()).collect();
    let sees = family.sizes.iter().any(|s| s.vision);
    let arrow = if open {
        Icon::ChevronDown
    } else {
        Icon::ChevronRight
    };
    let head = button(
        row![
            arrow.size(14.0).color(theme::muted()),
            column![
                row![text(&family.name).size(14).font(theme::BOLD)]
                    .push(sees.then(|| Icon::Image.size(12.0).color(theme::muted())))
                    .push(
                        family
                            .thinks
                            .then(|| Icon::Brain.size(12.0).color(theme::muted()))
                    )
                    .push(small(sizes.join("  ")).color(theme::muted()))
                    .spacing(8)
                    .align_y(Center),
                text(&family.about).size(13).color(theme::muted()),
            ]
            .spacing(3)
            .width(Fill),
        ]
        .push(best.map(|fit| badge(app, fit)))
        .spacing(12)
        .align_y(Center),
    )
    .width(Fill)
    .padding([12, 16])
    .style(theme::row)
    .on_press(Message::ToggleFamily(&family.name));
    let mut content = column![head];
    if open {
        let mut versions = column![].spacing(6);
        for size in &family.sizes {
            for choice in &size.options {
                versions = versions.push(version(app, size, choice));
            }
        }
        content = content
            .push(container(versions).padding(iced::padding::left(42).right(14).bottom(12).top(2)));
    }
    container(content)
        .width(Fill)
        .style(theme::outlined(theme::sidebar(), theme::line(), 14.0))
        .into()
}

fn version<'a>(app: &'a App, size: &'a Size, choice: &'a Choice) -> Element<'a, Message> {
    let needs = choice.memory(app.client.context);
    row![
        text(&size.size).size(14).font(theme::BOLD).width(52),
        hint(
            app,
            row![
                small(&choice.quant),
                // One explanation for each kind of file is enough.
                info(quant_help(&choice.quant)),
            ]
            .spacing(2)
            .align_y(Center)
            .width(96),
            Hint::quant(&choice.quant)
        ),
        small(format!("{} download", bytes(choice.bytes())))
            .color(theme::muted())
            .width(120),
        small(format!("{} of memory", bytes(needs)))
            .color(theme::muted())
            .width(Fill),
    ]
    .push(app.room().map(|room| badge(app, room.fit(needs))))
    .push(container(install_button(app, size, choice)).width(104))
    .spacing(10)
    .align_y(Center)
    .into()
}

fn quant_help(quant: &str) -> &'static str {
    match quant {
        "q4_K_M" => {
            "Compressed to about a quarter. This is the best choice for most computers: small, \
             quick and nearly as good as the original."
        }
        "q5_K_M" => "Compressed a little less. Slightly more exact, but bigger and slower.",
        "q8_0" => {
            "Compressed to half. Very close to the original, but about twice the size of q4. \
             Good if you have memory to spare."
        }
        _ => "The version that the makers of the model recommend.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_names_are_recognised() {
        for name in ["mistral", "qwen3:4b", "hf.co/bartowski/X-GGUF:Q4_K_M"] {
            assert!(is_model_name(name), "{name}");
        }
        for text in ["", "a", "best for cooking", "-x", "qwen3?"] {
            assert!(!is_model_name(text), "{text}");
        }
    }
}
