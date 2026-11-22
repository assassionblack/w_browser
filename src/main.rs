mod config;
use config::{load_config, Action};

mod keybindings;
use keybindings::InputMode;

use gtk::gdk;
use gtk::gio;
use gtk::prelude::*;
use gtk::{Application, ApplicationWindow, Box as GtkBox, Button, Entry, Label, Notebook, Orientation};
use webkit6::prelude::*;
use webkit6::WebView;
use webkit6::{NetworkProxyMode, NetworkProxySettings, NetworkSession};
use std::rc::Rc;
use std::cell::{Cell, RefCell};

fn active_webview(notebook: &Notebook) -> Option<WebView> {
    let page = notebook.nth_page(notebook.current_page())?;
    page.downcast::<WebView>().ok()
}

const COMMANDS: &[&str] = &[
    "back",
    "forward",
    "help",
    "home",
    "open",
    "proxy",
    "quit",
    "reload",
    "stop",
    "tab",
];

fn set_command_text(entry: &Entry, text: &str) {
    entry.set_text(text);

    let end = text.chars().count() as i32;
    entry.select_region(end, end);
    entry.set_position(end);
}

fn input_to_uri(input: &str) -> String {
    let input = input.trim();

    if input.contains("://") {
        input.to_string()
    } else if input.contains('.') && !input.contains(' ') {
        format!("https://{input}")
    } else {
        format!(
            "https://duckduckgo.com/?q={}",
            input.replace(' ', "+")
        )
    }
}

fn action_for_command(command: &str) -> Option<Action> {
    match command {
        "back" => Some(Action::Back),
        "forward" => Some(Action::Forward),
        "home" => Some(Action::Home),
        "reload" => Some(Action::Reload),
        "tab" => Some(Action::NewTab),
        _ => None,
    }
}

fn command_from_hint_row(row: &gtk::ListBoxRow) -> Option<String> {
    let row_box = row.child()?.downcast::<GtkBox>().ok()?;
    let command_label = row_box.first_child()?.downcast::<Label>().ok()?;
    Some(command_label.text().to_string())
}

fn switch_tab(notebook: &Notebook, previous: bool) {
    let count = notebook.n_pages();
    if count < 2 {
        return;
    }

    let current = notebook.current_page().unwrap_or(0);
    let next = if previous {
        if current == 0 { count - 1 } else { current - 1 }
    } else {
        (current + 1) % count
    };

    notebook.set_current_page(Some(next));
}

fn make_webview(
    notebook: &Notebook,
    session: &NetworkSession,
    uri: &str,
) -> WebView {
    let webview = WebView::builder()
        .network_session(session)
        .build();
    webview.set_hexpand(true);
    webview.set_vexpand(true);

    let tab_label = Label::new(Some("Новая вкладка"));
    let close_button = Button::with_label("×");
    close_button.set_has_frame(false);

    let tab_header = GtkBox::new(Orientation::Horizontal, 6);
    tab_header.append(&tab_label);
    tab_header.append(&close_button);

    notebook.append_page(&webview, Some(&tab_header));
    notebook.set_tab_reorderable(&webview, true);

    let tab_label_for_title = tab_label.clone();
    webview.connect_notify_local(Some("title"), move |view, _| {
        if let Some(title) = view.title() {
            tab_label_for_title.set_text(title.as_str());
        }
    });

    let notebook_weak = notebook.downgrade();
    let webview_weak = webview.downgrade();

    close_button.connect_clicked(move |_| {
        let (Some(notebook), Some(webview)) =
            (notebook_weak.upgrade(), webview_weak.upgrade())
        else {
            return;
        };

        if notebook.n_pages() > 1 {
            if let Some(page) = notebook.page_num(&webview) {
                notebook.remove_page(Some(page));
            }
        }
    });
    webview.load_uri(uri);

    webview
}

fn open_input(webview: &WebView, input: &str) {
    let input = input.trim();
    if input.is_empty() {
        return;
    }

    webview.load_uri(&input_to_uri(input));
}

fn scroll_webview(webview: &WebView, script: &str) {
    webview.evaluate_javascript(
        script,
        None,
        None,
        None::<&gio::Cancellable>,
        |_| {},
    );
}

fn build_ui(app: &Application) {
    let config = load_config().unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(1);
    });
    let homepage = config.browser.homepage.clone();
    let mode = Rc::new(Cell::new(InputMode::Normal));
    let command_open = Rc::new(Cell::new(false));
    let mode_for_keys = Rc::clone(&mode);
    let bindings = Rc::new(RefCell::new(config.keys));

    let notebook = Notebook::new();
    notebook.set_hexpand(true);
    notebook.set_vexpand(true);

    let session = NetworkSession::default()
        .expect("Не удалось получить стандартную WebKit-сессию");

    if let Some(proxy) = config.browser.proxy.as_deref() {
        let settings = NetworkProxySettings::new(Some(proxy), &[]);
        session.set_proxy_settings(NetworkProxyMode::Custom, Some(&settings));
    }

    make_webview(&notebook, &session, &homepage);

    let command_entry = Entry::builder()
        .placeholder_text("Введите команду")
        .hexpand(true)
        .build();

    let hints = gtk::ListBox::new();
    hints.set_selection_mode(gtk::SelectionMode::Single);

    let hints_scroll = gtk::ScrolledWindow::builder()
        .child(&hints)
        .max_content_height(360) // примерно половина окна 750 px
        .propagate_natural_height(true)
        .build();

    let hints_for_changed = hints.clone();
    let bindings_for_hints = Rc::clone(&bindings);

    command_entry.connect_changed(move |entry| {
        while let Some(child) = hints_for_changed.first_child() {
            hints_for_changed.remove(&child);
        }

        let text = entry.text();
        let command_part = text
            .strip_prefix(':')
            .unwrap_or(text.as_str())
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_lowercase();

        let bindings = bindings_for_hints.borrow();

        for command in COMMANDS {
            if !command.starts_with(&command_part) {
                continue;
            }

            let key = action_for_command(command)
                .map(|wanted_action| {
                    bindings.normal
                        .iter()
                        .filter_map(|(key, action)| {
                            (*action == wanted_action).then_some(key.as_str())
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default();
            let row = GtkBox::new(Orientation::Horizontal, 12);

            let command_label = Label::new(Some(command));
            command_label.set_halign(gtk::Align::Start);
            command_label.set_hexpand(true);

            let key_label = Label::new(Some(&key));
            key_label.set_halign(gtk::Align::End);

            row.append(&command_label);
            row.append(&key_label);
            hints_for_changed.append(&row);
        }
        if let Some(row) = hints_for_changed.row_at_index(0) {
            hints_for_changed.select_row(Some(&row));
        }
    });

    let hint_keys = gtk::EventControllerKey::new();
    let hints_for_keys = hints.clone();

    hint_keys.connect_key_pressed(move |_, key, _, _| {
        let mut count = 0;
        while hints_for_keys.row_at_index(count).is_some() {
            count += 1;
        }

        if count == 0 {
            return gtk::glib::Propagation::Proceed;
        }

        let current = hints_for_keys
            .selected_row()
            .map(|row| row.index())
            .unwrap_or(0);

        let next = match key {
            gdk::Key::Down | gdk::Key::Tab => (current + 1) % count,
            gdk::Key::Up => (current - 1 + count) % count,
            _ => return gtk::glib::Propagation::Proceed,
        };

        if let Some(row) = hints_for_keys.row_at_index(next) {
            hints_for_keys.select_row(Some(&row));
        }

        gtk::glib::Propagation::Stop
    });

    command_entry.add_controller(hint_keys);

    let command_panel = GtkBox::new(Orientation::Vertical, 4);
    command_panel.append(&command_entry);
    command_panel.append(&hints_scroll);
    command_panel.set_visible(false);

    let layout = GtkBox::new(Orientation::Vertical, 6);
    layout.append(&notebook);
    layout.append(&command_panel);

    let window = ApplicationWindow::builder()
        .application(app)
        .title("w_browser")
        .default_width(1100)
        .default_height(750)
        .child(&layout)
        .build();

    let notebook_for_address = notebook.clone();
    let app_for_commands = app.clone();

    let homepage_for_commands = homepage.clone();
    let session_for_address = session.clone();
    let command_open_for_activate = Rc::clone(&command_open);
    let command_panel_for_activate = command_panel.clone();
    command_entry.connect_activate(move |entry| {
        let Some(webview) = active_webview(&notebook_for_address) else {
            return;
        };

        let hints_for_activate = hints.clone();

        let typed_input = entry.text().trim().to_string();
        let selected_command = hints_for_activate
            .selected_row()
            .and_then(|row| command_from_hint_row(&row));

        let input = if let Some(command) = selected_command {
            let typed_command = typed_input
                .strip_prefix(':')
                .unwrap_or(&typed_input)
                .split_whitespace()
                .next()
                .unwrap_or("");

            if command.starts_with(typed_command) {
                let argument = typed_input
                    .strip_prefix(':')
                    .unwrap_or(&typed_input)
                    .split_once(char::is_whitespace)
                    .map(|(_, argument)| argument.trim())
                    .filter(|argument| !argument.is_empty());

                match argument {
                    Some(argument) => format!("{command} {argument}"),
                    None => command,
                }
            } else {
                typed_input
            }
        } else {
            typed_input
        };

        let command_line = input.strip_prefix(':').unwrap_or(&input);

        if !command_line.is_empty() {
            let mut parts = command_line.splitn(2, ' ');
            let command = parts.next().unwrap_or("");
            let argument = parts.next().unwrap_or("").trim();

            match command {
                "home" => webview.load_uri(&homepage_for_commands),
                "back" => webview.go_back(),
                "forward" => webview.go_forward(),
                "reload" => webview.reload(),
                "stop" => webview.stop_loading(),
                "quit" => app_for_commands.quit(),
                "open" if !argument.is_empty() => {
                    if let Some(address) = argument.strip_prefix("-t ") {
                        let address = address.trim();

                        if !address.is_empty() {
                            let uri = input_to_uri(address);
                            make_webview(
                                &notebook_for_address,
                                &session_for_address,
                                &uri,
                            );
                            notebook_for_address.set_current_page(
                                notebook_for_address.n_pages().checked_sub(1),
                            );
                        }
                    } else {
                        open_input(&webview, argument);
                    }
                }
                "tab" => {
                    make_webview(
                        &notebook_for_address,
                        &session_for_address,
                        &homepage_for_commands,
                    );
                    notebook_for_address.set_current_page(
                        notebook_for_address.n_pages().checked_sub(1),
                    );
                }
                "proxy" if argument == "off" => {
                    session_for_address.set_proxy_settings(NetworkProxyMode::NoProxy, None);
                }
                "proxy" if !argument.is_empty() => {
                    let settings = NetworkProxySettings::new(Some(argument), &[]);
                    session_for_address.set_proxy_settings(NetworkProxyMode::Custom, Some(&settings));
                }
                "help" => eprintln!(
                    "Команды: :open адрес или запрос, :back, :forward, \
                     :reload, :stop, :tab, :quit"
                ),
                _ => eprintln!("Неизвестная команда: :{command}"),
            }

            command_panel_for_activate.set_visible(false);
            command_open_for_activate.set(false);

            if let Some(webview) = active_webview(&notebook_for_address) {
                webview.grab_focus();
            }

            return;
        }

        command_panel_for_activate.set_visible(false);
        command_open_for_activate.set(false);
    });

    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let notebook_for_keys = notebook.clone();

    let bindings_for_keys = Rc::clone(&bindings);
    let homepage_for_keys = homepage.clone();
    let session_for_keys = session.clone();
    let command_entry_for_keys = command_entry.clone();
    let command_panel_for_keys = command_panel.clone();
    let command_open_for_keys = Rc::clone(&command_open);

    keys.connect_key_pressed(move |_, key, _, state| {
        if command_open_for_keys.get() {
            if key == gdk::Key::Escape {
                command_open_for_keys.set(false);
                command_panel_for_keys.set_visible(false);

                if let Some(webview) = active_webview(&notebook_for_keys) {
                    webview.grab_focus();
                }

                return gtk::glib::Propagation::Stop;
            }

            return gtk::glib::Propagation::Proceed;
        }

        if mode_for_keys.get() == InputMode::Normal && key == gdk::Key::colon {
            mode_for_keys.set(InputMode::Normal);
            command_open_for_keys.set(true);
            command_panel_for_keys.set_visible(true);
            set_command_text(&command_entry_for_keys, "");
            command_entry_for_keys.grab_focus();

            return gtk::glib::Propagation::Stop;
        }
        if mode_for_keys.get() == InputMode::Insert && key == gdk::Key::Escape {
            mode_for_keys.set(InputMode::Normal);

            if let Some(webview) = active_webview(&notebook_for_keys) {
                webview.grab_focus();
            }

            return gtk::glib::Propagation::Stop;
        }

        let action = {
            let bindings = bindings_for_keys.borrow();
            let key_map = match mode_for_keys.get() {
                InputMode::Normal => &bindings.normal,
                InputMode::Insert => &bindings.insert,
            };

            keybindings::action_for(key_map, key, state)
        };

        if let Some(action) = action {
            match action {
                Action::EnterInsertMode => {
                    mode_for_keys.set(InputMode::Insert);

                    if let Some(webview) = active_webview(&notebook_for_keys) {
                        webview.grab_focus();
                    }
                }
                Action::Home => {
                    if let Some(webview) = active_webview(&notebook_for_keys) {
                        webview.load_uri(&homepage_for_keys);
                    }
                }
                Action::FocusAddress => {
                    mode_for_keys.set(InputMode::Normal);
                    command_open_for_keys.set(true);
                    command_panel_for_keys.set_visible(true);
                    set_command_text(&command_entry_for_keys, ":");
                    command_entry_for_keys.grab_focus();
                }
                Action::FocusWebview => {
                    mode_for_keys.set(InputMode::Normal);
                    command_open_for_keys.set(false);
                    command_panel_for_keys.set_visible(false);

                    if let Some(webview) = active_webview(&notebook_for_keys) {
                        webview.grab_focus();
                    }
                }
                Action::NewTab => {
                    make_webview(
                        &notebook_for_keys,
                        &session_for_keys,
                        &homepage_for_keys
                    );
                    notebook_for_keys.set_current_page(
                        notebook_for_keys.n_pages().checked_sub(1),
                    );
                }
                Action::CloseTab => {
                    if notebook_for_keys.n_pages() > 1 {
                        if let Some(page) = notebook_for_keys.current_page() {
                            notebook_for_keys.remove_page(Some(page));
                        }
                    }
                }
                Action::NextTab => {
                    switch_tab(&notebook_for_keys, false);
                }
                Action::PreviousTab => {
                    switch_tab(&notebook_for_keys, true);
                }
                Action::Back => {
                    if let Some(webview) = active_webview(&notebook_for_keys) {
                        webview.go_back();
                    }
                }
                Action::Forward => {
                    if let Some(webview) = active_webview(&notebook_for_keys) {
                        webview.go_forward();
                    }
                }
                Action::Reload => {
                    if let Some(webview) = active_webview(&notebook_for_keys) {
                        webview.reload();
                    }
                }
                Action::ReloadConfig => match load_config() {
                    Ok(updated) => {
                        *bindings_for_keys.borrow_mut() = updated.keys;
                        eprintln!("Конфигурация клавиш перечитана");
                    }
                    Err(error) => {
                        eprintln!("Не удалось перечитать конфигурацию: {error}");
                    }
                },
                Action::Open => {
                    mode_for_keys.set(InputMode::Normal);
                    command_open_for_keys.set(true);
                    command_panel_for_keys.set_visible(true);

                    command_entry_for_keys.set_text("open ");
                    command_entry_for_keys.grab_focus();

                    let end = "open ".len() as i32;
                    command_entry_for_keys.select_region(end, end);
                    command_entry_for_keys.set_position(end);
                }
                Action::OpenNewTab => {
                    mode_for_keys.set(InputMode::Normal);
                    command_open_for_keys.set(true);
                    command_panel_for_keys.set_visible(true);

                    command_entry_for_keys.set_text("open -t ");
                    command_entry_for_keys.grab_focus();

                    let end = "open -t ".len() as i32;
                    command_entry_for_keys.select_region(end, end);
                    command_entry_for_keys.set_position(end);
                }
                Action::ScrollDown => {
                    if let Some(webview) = active_webview(&notebook_for_keys) {
                        scroll_webview(&webview, "window.scrollBy(0, 40)");
                    }
                }
                Action::ScrollUp => {
                    if let Some(webview) = active_webview(&notebook_for_keys) {
                        scroll_webview(&webview, "window.scrollBy(0, -40)");
                    }
                }
                Action::ScrollLeft => {
                    if let Some(webview) = active_webview(&notebook_for_keys) {
                        scroll_webview(&webview, "window.scrollBy(-40, 0)");
                    }
                }
                Action::ScrollRight => {
                    if let Some(webview) = active_webview(&notebook_for_keys) {
                        scroll_webview(&webview, "window.scrollBy(40, 0)");
                    }
                }
                Action::PageDown => {
                    if let Some(webview) = active_webview(&notebook_for_keys) {
                        scroll_webview(&webview, "window.scrollBy(0, window.innerHeight)");
                    }
                }
                Action::PageUp => {
                    if let Some(webview) = active_webview(&notebook_for_keys) {
                        scroll_webview(&webview, "window.scrollBy(0, -window.innerHeight)");
                    }
                }
                Action::HalfPageDown => {
                    if let Some(webview) = active_webview(&notebook_for_keys) {
                        scroll_webview(&webview, "window.scrollBy(0, window.innerHeight / 2)");
                    }
                }
                Action::HalfPageUp => {
                    if let Some(webview) = active_webview(&notebook_for_keys) {
                        scroll_webview(&webview, "window.scrollBy(0, -window.innerHeight / 2)");
                    }
                }
            }

            return gtk::glib::Propagation::Stop;
        }

        match mode_for_keys.get() {
            InputMode::Normal => gtk::glib::Propagation::Stop,
            InputMode::Insert => gtk::glib::Propagation::Proceed,
        }
        // gtk::glib::Propagation::Proceed
    });

    window.add_controller(keys);
    window.present();

    if let Some(webview) = active_webview(&notebook) {
        webview.grab_focus();
    }
}

fn main() {
    let app = Application::builder()
        .application_id("local.w_browser")
        .build();

    app.connect_activate(build_ui);
    app.run();
}
