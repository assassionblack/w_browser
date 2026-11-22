use super::hints;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{Application, Box as GtkBox, Entry, ListBox, Notebook};
use webkit6::prelude::*;
use webkit6::{NetworkProxyMode, NetworkProxySettings, NetworkSession};

use crate::browser::{active_webview, input_to_uri, make_webview, scroll_webview, switch_tab};
use crate::config::{load_config, Action, KeyBindings};
use crate::marks;

pub(super) fn set_command_text(entry: &Entry, text: &str) {
    entry.set_text(text);
    entry.set_position(-1);
    entry.select_region(-1, -1);
}

pub(super) fn action_for_command(command: &str) -> Option<Action> {
    let command = command.strip_prefix(':').unwrap_or(command);

    match command {
        "back" => Some(Action::Back),
        "close" => Some(Action::CloseTab),
        "forward" => Some(Action::Forward),
        "half-page-down" => Some(Action::HalfPageDown),
        "half-page-up" => Some(Action::HalfPageUp),
        "home" => Some(Action::Home),
        "open" => Some(Action::Open),
        "page-down" => Some(Action::PageDown),
        "page-up" => Some(Action::PageUp),
        "reload" => Some(Action::Reload),
        "reload-config" => Some(Action::ReloadConfig),
        "scroll-bottom" => Some(Action::ScrollToBottom),
        "scroll-down" => Some(Action::ScrollDown),
        "scroll-left" => Some(Action::ScrollLeft),
        "scroll-right" => Some(Action::ScrollRight),
        "scroll-top" => Some(Action::ScrollToTop),
        "scroll-up" => Some(Action::ScrollUp),
        "tab" => Some(Action::NewTab),
        "tab-next" => Some(Action::NextTab),
        "tab-prev" => Some(Action::PreviousTab),
        _ => None,
    }
}
pub(super) fn action_to_command(action: Action) -> Option<&'static str> {
    match action {
        Action::NewTab => Some("tab"),
        Action::CloseTab => Some("close"),
        Action::NextTab => Some("tab-next"),
        Action::PreviousTab => Some("tab-prev"),
        Action::Back => Some("back"),
        Action::Forward => Some("forward"),
        Action::Reload => Some("reload"),
        Action::ReloadConfig => Some("reload-config"),
        Action::Home => Some("home"),
        Action::ScrollDown => Some("scroll-down"),
        Action::ScrollUp => Some("scroll-up"),
        Action::ScrollLeft => Some("scroll-left"),
        Action::ScrollRight => Some("scroll-right"),
        Action::PageDown => Some("page-down"),
        Action::PageUp => Some("page-up"),
        Action::HalfPageDown => Some("half-page-down"),
        Action::HalfPageUp => Some("half-page-up"),
        Action::ScrollToTop => Some("scroll-top"),
        Action::ScrollToBottom => Some("scroll-bottom"),
        Action::FocusAddress
        | Action::FocusWebview
        | Action::EnterInsertMode
        | Action::Open
        | Action::OpenNewTab => None,
    }
}

pub(super) fn submit_command(entry: &Entry, command: &str) {
    set_command_text(entry, &format!(":{command}<Return>"));
    entry.emit_by_name::<()>("activate", &[]);
}

pub(super) fn connect_activate(
    entry: &Entry,
    hints: &ListBox,
    notebook: &Notebook,
    app: &Application,
    homepage: &Rc<RefCell<String>>,
    session: &NetworkSession,
    command_panel: &GtkBox,
    command_open: &Rc<Cell<bool>>,
    bindings: &Rc<RefCell<KeyBindings>>,
) {
    let notebook_for_address = notebook.clone();
    let app_for_commands = app.clone();
    let homepage_for_commands = Rc::clone(homepage);
    let session_for_address = session.clone();
    let command_open_for_activate = Rc::clone(command_open);
    let command_panel_for_activate = command_panel.clone();
    let bindings_for_activate = Rc::clone(bindings);
    let hints_for_activate = hints.clone();

    entry.connect_activate(move |entry| {
        // Перенесённое тело обработчика.
        let Some(webview) = active_webview(&notebook_for_address) else {
            return;
        };

        let typed_input = entry
            .text()
            .trim()
            .strip_suffix("<Return>")
            .unwrap_or(entry.text().trim())
            .to_string();
        let selected_command = hints_for_activate
            .selected_row()
            .and_then(|row| hints::command_from_hint_row(&row));

        let input = if let Some(selected) = selected_command {
            let typed_command = typed_input
                .strip_prefix(':')
                .unwrap_or(&typed_input)
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();

            let selected_command = selected
                .split_whitespace()
                .next()
                .unwrap_or("");

            if typed_command.is_empty() || !selected_command.starts_with(&typed_command) {
                typed_input
            } else if selected.split_whitespace().count() > 1 {
                // Например, выбранная закладка или quickmark:
                // строка уже содержит всю команду и её аргументы.
                selected
            } else {
                // Обычная подсказка команды: сохраняем аргумент,
                // который пользователь уже ввёл, например ":open -t".
                let argument = typed_input
                    .strip_prefix(':')
                    .unwrap_or(&typed_input)
                    .split_once(char::is_whitespace)
                    .map(|(_, argument)| argument.trim())
                    .filter(|argument| !argument.is_empty());

                match argument {
                    Some(argument) => format!("{selected} {argument}"),
                    None => selected,
                }
            }
        } else {
            typed_input
        };

        let command_line = input.strip_prefix(':').unwrap_or(&input);

        if !command_line.is_empty() {
            let (command, argument) = command_line
                .split_once(char::is_whitespace)
                .unwrap_or((command_line, ""));
            let argument = argument.trim();

            match command {
                "close" => {
                    if notebook_for_address.n_pages() > 1 {
                        if let Some(page) = notebook_for_address.current_page() {
                            notebook_for_address.remove_page(Some(page));
                        }
                    }
                }
                "tab-next" => switch_tab(&notebook_for_address, false),
                "tab-prev" => switch_tab(&notebook_for_address, true),
                "scroll-down" => scroll_webview(&webview, "window.scrollBy(0, 40)"),
                "scroll-up" => scroll_webview(&webview, "window.scrollBy(0, -40)"),
                "scroll-left" => scroll_webview(&webview, "window.scrollBy(-40, 0)"),
                "scroll-right" => scroll_webview(&webview, "window.scrollBy(40, 0)"),
                "page-down" => scroll_webview(&webview, "window.scrollBy(0, window.innerHeight)"),
                "page-up" => scroll_webview(&webview, "window.scrollBy(0, -window.innerHeight)"),
                "half-page-down" => {
                    scroll_webview(&webview, "window.scrollBy(0, window.innerHeight / 2)")
                }
                "half-page-up" => {
                    scroll_webview(&webview, "window.scrollBy(0, -window.innerHeight / 2)")
                }
                "scroll-top" => scroll_webview(&webview, "window.scrollTo(0, 0)"),
                "scroll-bottom" => {
                    scroll_webview(&webview, "window.scrollTo(0, document.body.scrollHeight)")
                }
                "home" => webview.load_uri(homepage_for_commands.borrow().as_str()),
                "back" => webview.go_back(),
                "forward" => webview.go_forward(),
                "reload" => webview.reload(),
                "stop" => webview.stop_loading(),
                "quit" => app_for_commands.quit(),
                "tab" => {
                    make_webview(
                        &notebook_for_address,
                        &session_for_address,
                        homepage_for_commands.borrow().as_str(),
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
                "bookmark" => {
                    if let Some(uri) = webview.uri() {
                        let title = webview.title().unwrap_or_else(|| uri.clone());

                        if let Err(error) = marks::add_bookmark(uri.as_str(), title.as_str()) {
                            eprintln!("Не удалось сохранить закладку: {error}");
                        }
                    } else {
                        eprintln!("У текущей страницы нет адреса");
                    }
                }
                "quickmark" if !argument.is_empty() => {
                    if let Some(uri) = webview.uri() {
                        if let Err(error) = marks::set_quickmark(argument, uri.as_str()) {
                            eprintln!("Не удалось сохранить quickmark: {error}");
                        }
                    } else {
                        eprintln!("У текущей страницы нет адреса");
                    }
                }
                "quickmark" => {
                    eprintln!("Использование: :quickmark название");
                }
                "open" if !argument.is_empty() => {
                    let mut parts = argument.splitn(2, char::is_whitespace);
                    let first = parts.next().unwrap_or("");
                    let rest = parts.next().unwrap_or("").trim();

                    let (new_tab, target) = if first == "-t" {
                        (true, rest)
                    } else {
                        (false, argument)
                    };

                    if !target.is_empty() {
                        let uri = match marks::get_quickmark(target) {
                            Ok(Some(uri)) => uri,
                            Ok(None) => input_to_uri(target),
                            Err(error) => {
                                eprintln!("Не удалось прочитать quickmarks: {error}");
                                input_to_uri(target)
                            }
                        };

                        if new_tab {
                            make_webview(&notebook_for_address, &session_for_address, &uri);
                            notebook_for_address.set_current_page(
                                notebook_for_address.n_pages().checked_sub(1),
                            );
                        } else {
                            webview.load_uri(&uri);
                        }
                    }
                }
                "help" => {
                    eprintln!("Команды: :{}", hints::COMMANDS.join(", :"));
                    eprintln!(
                        "Аргументы: :open адрес или запрос; :open -t адрес; \
                        :quickmark название; :proxy адрес|off"
                    );
                }
                "reload-config" => match load_config() {
                    Ok(updated) => {
                        *bindings_for_activate.borrow_mut() = updated.keys;
                        *homepage_for_commands.borrow_mut() = updated.browser.homepage;

                        match updated.browser.proxy.as_deref() {
                            Some(proxy) => {
                                let settings = NetworkProxySettings::new(Some(proxy), &[]);
                                session_for_address
                                    .set_proxy_settings(NetworkProxyMode::Custom, Some(&settings));
                            }
                            None => {
                                session_for_address
                                    .set_proxy_settings(NetworkProxyMode::NoProxy, None);
                            }
                        }

                        eprintln!("Конфигурация перечитана");
                    }
                    Err(error) => eprintln!("Не удалось перечитать конфигурацию: {error}"),
                },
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

}
