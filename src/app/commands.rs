use super::hints;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{Application, Box as GtkBox, Entry, ListBox, Notebook};
use webkit6::prelude::*;
use webkit6::{NetworkProxyMode, NetworkProxySettings, NetworkSession, WebView};

use crate::browser::{
    active_webview, input_to_uri, make_webview, scroll_webview, start_link_hints, switch_tab,
};
use crate::config::{load_config, Action, ConfigDocument, KeyBindings};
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
        "hint_links" => Some(Action::HintLinks),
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
        "quit" => Some(Action::Quit),
        _ => None,
    }
}
pub(super) fn action_to_command(action: Action) -> Option<&'static str> {
    match action {
        Action::HintLinks => Some("hint_links"),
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
        Action::Quit => Some("quit"),
        Action::FocusAddress
        | Action::FocusWebview
        | Action::EnterInsertMode
        | Action::HintLinksNewTab
        | Action::Open
        | Action::OpenNewTab => None,
    }
}

fn action_from_set_value(value: &str) -> Option<Action> {
    let value = value.trim().strip_prefix(':').unwrap_or(value.trim());

    if value.eq_ignore_ascii_case("hint_links -t") {
        return Some(Action::HintLinksNewTab);
    }

    match value.to_ascii_lowercase().as_str() {
        "focus_address" => Some(Action::FocusAddress),
        "focus_webview" => Some(Action::FocusWebview),
        "enter_insert_mode" => Some(Action::EnterInsertMode),
        _ => action_for_command(value),
    }
}

fn action_to_config_value(action: Action) -> &'static str {
    match action {
        Action::FocusAddress => "focus_address",
        Action::FocusWebview => "focus_webview",
        Action::EnterInsertMode => "enter_insert_mode",
        Action::NewTab => "new_tab",
        Action::CloseTab => "close_tab",
        Action::NextTab => "next_tab",
        Action::PreviousTab => "previous_tab",
        Action::Back => "back",
        Action::Forward => "forward",
        Action::Reload => "reload",
        Action::ReloadConfig => "reload_config",
        Action::Home => "home",
        Action::Open => "open",
        Action::OpenNewTab => "open_new_tab",
        Action::ScrollDown => "scroll_down",
        Action::ScrollUp => "scroll_up",
        Action::ScrollLeft => "scroll_left",
        Action::ScrollRight => "scroll_right",
        Action::PageDown => "page_down",
        Action::PageUp => "page_up",
        Action::HalfPageDown => "half_page_down",
        Action::HalfPageUp => "half_page_up",
        Action::ScrollToTop => "scroll_to_top",
        Action::ScrollToBottom => "scroll_to_bottom",
        Action::HintLinks => "hint_links",
        Action::HintLinksNewTab => "hint_links_new_tab",
        Action::Quit => "quit",
    }
}

fn parse_set_arguments(argument: &str) -> Result<(Vec<String>, String), String> {
    let parts = argument.split_whitespace().collect::<Vec<_>>();

    match parts.as_slice() {
        // :set keys.insert Escape focus_webview
        [section, key, value] if section.contains('.') => {
            Ok((vec![(*section).to_string(), (*key).to_string()], (*value).to_string()))
        }

        // :set browser.homepage https://example.com
        [path, values @ ..] if path.contains('.') && !values.is_empty() => {
            Ok((path.split('.').map(str::to_string).collect(), values.join(" ")))
        }

        // :set f :hint_links
        // :set f :hint_links -t
        [key, values @ ..] if !values.is_empty() => {
            Ok((
                vec!["keys".to_string(), "normal".to_string(), (*key).to_string()],
                values.join(" "),
            ))
        }

        _ => Err(
            "Использование: :set <key> <value> или :set keys.<mode> <key> <value>"
                .to_string(),
        ),
    }
}

pub(super) fn submit_command(entry: &Entry, command: &str) {
    set_command_text(entry, &format!(":{command}<Return>"));
    entry.emit_by_name::<()>("activate", &[]);
}

pub(super) fn save_session(notebook: &Notebook) {
    let mut tabs = Vec::new();

    for index in 0..notebook.n_pages() {
        let Some(page) = notebook.nth_page(Some(index)) else {
            continue;
        };

        let Ok(webview) = page.downcast::<WebView>() else {
            eprintln!("Не удалось получить WebView вкладки {index}; вкладка не сохранена");
            continue;
        };

        if let Some(uri) = webview.uri() {
            tabs.push(uri.to_string());
        }
    }

    if tabs.is_empty() {
        return;
    }

    let active_tab = notebook
        .current_page()
        .unwrap_or(0)
        .min(tabs.len().saturating_sub(1) as u32) as usize;

    let state = crate::session::Session { tabs, active_tab };

    if let Err(error) = crate::session::save(&state) {
        eprintln!("Не удалось сохранить сессию: {error}");
    }
}

pub(super) fn connect_activate(
    config_document: &Rc<RefCell<ConfigDocument>>,
    entry: &Entry,
    hints: &ListBox,
    notebook: &Notebook,
    app: &Application,
    homepage: &Rc<RefCell<String>>,
    session: &NetworkSession,
    command_panel: &GtkBox,
    layout: &GtkBox,
    command_open: &Rc<Cell<bool>>,
    bindings: &Rc<RefCell<KeyBindings>>,
    link_hints_active: &Rc<Cell<bool>>,
    hint_letter_count: &Rc<Cell<u8>>,
) {
    let notebook_for_address = notebook.clone();
    let app_for_commands = app.clone();
    let homepage_for_commands = Rc::clone(homepage);
    let session_for_address = session.clone();
    let command_open_for_activate = Rc::clone(command_open);
    let command_panel_for_activate = command_panel.clone();
    let bindings_for_activate = Rc::clone(bindings);
    let hints_for_activate = hints.clone();
    let link_hints_active_for_activate = Rc::clone(link_hints_active);
    let hint_letter_count_for_activate = Rc::clone(hint_letter_count);
    let config_document_for_commands = Rc::clone(config_document);
    let layout_for_activate = layout.clone();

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

        let input = match selected_command {
            Some(selected) if !typed_input.is_empty() && selected.starts_with(&typed_input) => {
                selected
            }
            _ => typed_input,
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
                "hint_links" => {
                    let new_tab = argument == "-t";
                    link_hints_active_for_activate.set(true);
                    hint_letter_count_for_activate.set(0);
                    start_link_hints(&webview, new_tab);
                }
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
                "quit" => {
                    save_session(&notebook_for_address);
                    app_for_commands.quit();
                }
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
                "open" => {
                    let (new_tab, target) = if argument == "-t" {
                        (true, "")
                    } else if let Some(target) = argument.strip_prefix("-t ") {
                        (true, target.trim())
                    } else {
                        (false, argument)
                    };

                    let uri = if target.is_empty() {
                        homepage_for_commands.borrow().clone()
                    } else {
                        match marks::get_quickmark(target) {
                            Ok(Some(uri)) => uri,
                            Ok(None) => input_to_uri(target),
                            Err(error) => {
                                eprintln!("Не удалось прочитать quickmarks: {error}");
                                input_to_uri(target)
                            }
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
                "history" => {
                    if argument.is_empty() || argument == "-t" {
                        match crate::history::render_html() {
                            Ok(html) => {
                                let history_view = if argument == "-t" {
                                    make_webview(
                                        &notebook_for_address,
                                        &session_for_address,
                                        "about:blank",
                                    )
                                } else {
                                    webview.clone()
                                };

                                history_view.load_html(&html, None);

                                if argument == "-t" {
                                    notebook_for_address.set_current_page(
                                        notebook_for_address.n_pages().checked_sub(1),
                                    );
                                }
                            }
                            Err(error) => {
                                eprintln!("Не удалось прочитать историю: {error}");
                            }
                        }
                    } else {
                        eprintln!("Использование: :history [-t]");
                    }
                }
                "help" => {
                    eprintln!("Команды: :{}", hints::COMMANDS.join(", :"));
                    eprintln!(
                        "Аргументы: :open адрес или запрос; :open -t адрес; \
                        :quickmark название; :proxy адрес|off"
                    );
                }
                "style" => match argument {
                    "darkmode" => layout_for_activate.add_css_class("browser-dark"),
                    "lightmode" => layout_for_activate.remove_css_class("browser-dark"),
                    _ => eprintln!("Использование: :style darkmode|lightmode"),
                },
                "set" => match parse_set_arguments(argument) {
                    Ok((path, value)) => {
                        let path_refs = path.iter().map(String::as_str).collect::<Vec<_>>();

                        let action = if path_refs.first() == Some(&"keys") {
                            match action_from_set_value(&value) {
                                Some(action) => Some(action),
                                None => {
                                    eprintln!("Неизвестное действие: {value}");
                                    None
                                }
                            }
                        } else {
                            None
                        };

                        if path_refs.first() != Some(&"keys") || action.is_some() {
                            let result = {
                                let mut document = config_document_for_commands.borrow_mut();
                                document
                                    .set_string(
                                        &path_refs,
                                        if path_refs.first() == Some(&"keys") {
                                            action
                                                .map(action_to_config_value)
                                                .expect("действие для keys уже проверено")
                                        } else {
                                            &value
                                        },
                                    )
                                    .and_then(|()| document.config())
                            };

                            match result {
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

                                    eprintln!("Настройка обновлена в памяти");
                                }
                                Err(error) => eprintln!("Не удалось изменить настройку: {error}"),
                            }
                        }
                    }
                    Err(error) => eprintln!("{error}"),
                },

                "config_rewrite" => {
                    match config_document_for_commands.borrow().save() {
                        Ok(()) => eprintln!("Конфигурация сохранена"),
                        Err(error) => eprintln!("Не удалось сохранить конфигурацию: {error}"),
                    }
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
