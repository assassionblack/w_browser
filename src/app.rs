mod commands;
mod hints;
mod keys;

use crate::browser::{
    active_webview, make_webview
};
use crate::keybindings::InputMode;
use crate::marks;

use gtk::gdk;
use gtk::prelude::*;
use gtk::{Application, ApplicationWindow, Box as GtkBox, Entry, Label, Notebook, Orientation};
use webkit6::{NetworkProxyMode, NetworkProxySettings, NetworkSession};
use webkit6::prelude::*;
use std::rc::Rc;
use std::cell::{Cell, RefCell};
use std::time::Duration;

fn install_statusbar_css() {
    let Some(display) = gdk::Display::default() else {
        return;
    };

    let css = gtk::CssProvider::new();
    css.load_from_data(
        ".insert-mode, .insert-mode label {
            color: #ffffff;
            background-color: #008800; }"
    );

    gtk::style_context_add_provider_for_display(
        &display,
        &css,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

fn install_style_css() {
    let Some(display) = gdk::Display::default() else {
        return;
    };

    let css = gtk::CssProvider::new();
    css.load_from_data(
        "
        .browser-dark notebook,
        .browser-dark notebook > header,
        .browser-dark notebook > header > tabs > tab {
            background-color: #202124;
        }

        .browser-dark notebook > header > tabs > tab label {
            color: #e8eaed;
        }

        .browser-dark notebook > header > tabs > tab:checked {
            background-color: #303134;
        }

        .browser-dark notebook > header > tabs > tab:checked label {
            color: #ffffff;
        }

        .browser-dark {
            background-color: #202124;
            color: #e8eaed;
        }

        .browser-dark .statusbar,
        .browser-dark .hints-panel {
            background-color: #202124;
            color: #e8eaed;
        }

        .browser-dark entry {
            background-color: #303134;
            color: #e8eaed;
            caret-color: #e8eaed;
        }

        .browser-dark list,
        .browser-dark row {
            background-color: #202124;
            color: #e8eaed;
        }

        .browser-dark row:selected {
            background-color: #3c4043;
            color: #ffffff;
        }

        .browser-dark label {
            color: #e8eaed;
        }

        .browser-dark .statusbar.insert-mode,
        .browser-dark .statusbar.insert-mode label {
            color: #ffffff;
            background-color: #008800;
        }

        .browser-dark .statusbar.insert-mode,
        .browser-dark .statusbar.insert-mode label {
            color: #ffffff;
            background-color: #008800;
        }
        "
    );

    gtk::style_context_add_provider_for_display(
        &display,
        &css,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}

pub(crate) fn build_ui(app: &Application) {
    let (config, config_document) =
        crate::config::ConfigDocument::load().unwrap_or_else(|error| {
            eprintln!("{error}");
            std::process::exit(1);
        });

    let config_document = Rc::new(RefCell::new(config_document));
    let homepage = Rc::new(RefCell::new(config.browser.homepage.clone()));
    let mode = Rc::new(Cell::new(InputMode::Normal));
    let command_open = Rc::new(Cell::new(false));
    let link_hints_active = Rc::new(Cell::new(false));
    let hint_letter_count = Rc::new(Cell::new(0_u8));
    let bindings = Rc::new(RefCell::new(config.keys));
    let pending_g = Rc::new(Cell::new(false));

    let notebook = Notebook::new();
    notebook.set_hexpand(true);
    notebook.set_vexpand(true);

    let session = NetworkSession::default()
        .expect("Не удалось получить стандартную WebKit-сессию");

    if let Some(proxy) = config.browser.proxy.as_deref() {
        let settings = NetworkProxySettings::new(Some(proxy), &[]);
        session.set_proxy_settings(NetworkProxyMode::Custom, Some(&settings));
    }

    let saved_session = crate::session::load()
        .filter(|saved| !saved.tabs.is_empty());

    if let Some(saved) = saved_session {
        let last_index = saved.tabs.len() - 1;

        for uri in &saved.tabs {
            make_webview(&notebook, &session, uri);
        }

        let active_index = saved.active_tab.min(last_index) as u32;
        notebook.set_current_page(Some(active_index));
    } else {
        make_webview(&notebook, &session, &homepage.borrow());
    }

    let command_entry = Entry::builder()
        .placeholder_text("Введите команду")
        .hexpand(true)
        .build();

    let statusbar = GtkBox::new(Orientation::Horizontal, 12);
    statusbar.add_css_class("statusbar");
    statusbar.set_hexpand(true);

    let status_mode = Label::new(None);

    let status_uri = Label::new(None);
    status_uri.set_halign(gtk::Align::End);
    status_uri.set_hexpand(false);
    status_uri.set_ellipsize(gtk::pango::EllipsizeMode::Middle);

    let status_position = Label::new(Some("[top]"));
    let status_tabs = Label::new(None);
    let status_time = Label::new(None);

    let command_panel = GtkBox::new(Orientation::Horizontal, 0);
    command_panel.set_hexpand(true);
    command_panel.append(&command_entry);
    command_panel.set_visible(false);

    statusbar.append(&command_panel);
    statusbar.append(&status_mode);

    let status_spacer = GtkBox::new(Orientation::Horizontal, 0);
    status_spacer.set_hexpand(true);
    statusbar.append(&status_spacer);

    statusbar.append(&status_uri);
    statusbar.append(&status_position);
    statusbar.append(&status_tabs);
    statusbar.append(&status_time);

    install_statusbar_css();

    let hints = gtk::ListBox::new();
    hints.set_selection_mode(gtk::SelectionMode::Single);

    let hint_items = Rc::new(RefCell::new(Vec::<String>::new()));
    let hint_index = Rc::new(Cell::new(0));
    let suppress_hint_refresh = Rc::new(Cell::new(false));

    let hints_scroll = gtk::ScrolledWindow::builder()
        .child(&hints)
        .max_content_height(360) // примерно половина окна 750 px
        .propagate_natural_height(true)
        .build();

    let hints_panel = GtkBox::new(Orientation::Vertical, 4);
    hints_panel.add_css_class("hints-panel");
    hints_panel.append(&hints_scroll);
    hints_panel.set_visible(false);

    let hints_panel_for_enter = hints_panel.clone();
    command_entry.connect_activate(move |_| {
        hints_panel_for_enter.set_visible(false);
    });

    let hints_for_changed = hints.clone();
    let bindings_for_hints = Rc::clone(&bindings);

    let items_for_changed = Rc::clone(&hint_items);
    let index_for_changed = Rc::clone(&hint_index);
    let suppress_for_changed = Rc::clone(&suppress_hint_refresh);
    let config_document_for_hints = Rc::clone(&config_document);
    let hints_panel_for_changed = hints_panel.clone();
    command_entry.connect_changed(move |entry| {
        // Tab меняет только текст Entry: список и порядок вариантов сохраняются.
        if suppress_for_changed.replace(false) {
            return;
        }

        let current_text = entry.text().to_string();
        if items_for_changed
            .borrow()
            .iter()
            .any(|item| item == &current_text)
        {
            return;
        }

        items_for_changed.borrow_mut().clear();
        index_for_changed.set(0);
        hints_for_changed.unselect_all();

        while let Some(child) = hints_for_changed.first_child() {
            hints_for_changed.remove(&child);
        }

        let input = current_text;
        let mut suggestions = Vec::<(String, String)>::new();

        if input.starts_with(':') {
            if !input.chars().any(char::is_whitespace) {
                // Пока набирается имя команды — показываем только команды.
                let bindings = bindings_for_hints.borrow();

                for command in hints::COMMANDS {
                    if !command.starts_with(&input) {
                        continue;
                    }

                    let key = commands::action_for_command(command)
                        .map(|wanted_action| {
                            bindings
                                .normal
                                .iter()
                                .filter_map(|(key, action)| {
                                    (*action == wanted_action).then_some(key.as_str())
                                })
                                .collect::<Vec<_>>()
                                .join(", ")
                        })
                        .unwrap_or_default();

                    suggestions.push(((*command).to_string(), key));
                }
            } else if let Some((command, remainder)) =
                input.split_once(char::is_whitespace)
            {
                if command == ":open" {
                    let remainder = remainder.trim_start();
                    let mut parts = remainder.splitn(2, char::is_whitespace);
                    let first = parts.next().unwrap_or("");
                    let new_tab = first == "-t";
                    let target_prefix = if new_tab {
                        parts.next().unwrap_or("").trim_start()
                    } else {
                        remainder
                    };

                    if let Ok(bookmarks) = marks::list_bookmarks() {
                        let query = target_prefix.to_lowercase();

                        for (uri, title) in bookmarks {
                            let matches = query.is_empty()
                                || uri.to_lowercase().contains(&query)
                                || title.to_lowercase().contains(&query);

                            if matches {
                                let suggestion = if new_tab {
                                    format!(":open -t {uri}")
                                } else {
                                    format!(":open {uri}")
                                };

                                suggestions.push((suggestion, title));
                            }
                        }
                    }

                    if let Ok(quickmarks) = marks::list_quickmarks() {
                        let query = target_prefix.to_lowercase();

                        for (name, uri) in quickmarks {
                            let matches = query.is_empty()
                                || name.to_lowercase().contains(&query)
                                || uri.to_lowercase().contains(&query);

                            if matches {
                                let suggestion = if new_tab {
                                    format!(":open -t {name}")
                                } else {
                                    format!(":open {name}")
                                };

                                suggestions.push((suggestion, name));
                            }
                        }
                    }

                    // target_prefix оставлен для следующего шага: им можно будет
                    // фильтровать цели отдельно, если понадобится.
                    let _ = target_prefix;
                }
                else if let Some((command, remainder)) = input.split_once(char::is_whitespace) {
                    if command.eq_ignore_ascii_case(":set") {
                        let typed = remainder.trim_start();

                        let paths = config_document_for_hints
                            .borrow()
                            .setting_paths();

                        for path in paths {
                            let suggestion = format!(":set {path}");

                            if suggestion
                                .get(..input.trim_end().len())
                                .is_some_and(|prefix| prefix.eq_ignore_ascii_case(input.trim_end()))
                            {
                                suggestions.push((suggestion, "параметр".to_string()));
                            }
                        }

                        let _ = typed;
                    }
                }
            }
        }

        for (suggestion, key) in suggestions {
            items_for_changed
                .borrow_mut()
                .push(suggestion.clone());

            let row = GtkBox::new(Orientation::Horizontal, 12);

            let command_label = Label::new(Some(&suggestion));
            command_label.set_halign(gtk::Align::Start);
            command_label.set_hexpand(true);

            let detail_label = Label::new(Some(&key));
            detail_label.set_halign(gtk::Align::End);
            detail_label.set_max_width_chars(40);
            detail_label.set_ellipsize(gtk::pango::EllipsizeMode::End);

            row.append(&command_label);
            row.append(&detail_label);
            hints_for_changed.append(&row);
        }

        hints_panel_for_changed.set_visible(
            hints_for_changed.row_at_index(0).is_some()
        );
    });

    let hint_keys = gtk::EventControllerKey::new();
    let hints_for_keys = hints.clone();
    let entry_for_keys = command_entry.clone();
    let items_for_keys = Rc::clone(&hint_items);
    let index_for_keys = Rc::clone(&hint_index);
    let suppress_for_keys = Rc::clone(&suppress_hint_refresh);
    let scroll_for_keys = hints_scroll.clone();

    hint_keys.connect_key_pressed(move |_, key, _, state| {
        let shift_tab = key == gdk::Key::ISO_Left_Tab
            || (key == gdk::Key::Tab
                && state.contains(gdk::ModifierType::SHIFT_MASK));

        if key == gdk::Key::Tab && shift_tab == false {
            let mut count = 0usize;
            while hints_for_keys.row_at_index(count as i32).is_some() {
                count += 1;
            }

            if count == 0 {
                return gtk::glib::Propagation::Proceed;
            }

            let current = hints_for_keys
                .selected_row()
                .map(|row| row.index() as usize)
                .unwrap_or(0);

            let items = items_for_keys.borrow();
            if items.len() != count {
                return gtk::glib::Propagation::Proceed;
            }

            let current_is_in_entry = items
                .get(current)
                .is_some_and(|item| item == entry_for_keys.text().as_str());

            let next = if current_is_in_entry {
                (current + 1) % count
            } else {
                current
            };

            let suggestion = items[next].clone();
            drop(items);

            index_for_keys.set(next);

            if entry_for_keys.text().as_str() != suggestion {
                suppress_for_keys.set(true);
                commands::set_command_text(&entry_for_keys, &suggestion);
            }

            if let Some(row) = hints_for_keys.row_at_index(next as i32) {
                hints_for_keys.select_row(Some(&row));

                let row_for_scroll = row.clone();
                let hints_for_scroll = hints_for_keys.clone();
                let scroll_for_timeout = scroll_for_keys.clone();

                gtk::glib::timeout_add_local_once(Duration::from_millis(20), move || {
                    hints::scroll_hint_into_view(
                        &row_for_scroll,
                        &hints_for_scroll,
                        &scroll_for_timeout,
                    );
                });
            }

            return gtk::glib::Propagation::Stop;
        }
        if key != gdk::Key::Up
            && key != gdk::Key::Down
            && shift_tab == false
        {
            return gtk::glib::Propagation::Proceed;
        }

        let mut count = 0;
        while hints_for_keys.row_at_index(count).is_some() {
            count += 1;
        }

        if count == 0 {
            return gtk::glib::Propagation::Proceed;
        }

        let items = items_for_keys.borrow();

        if items.len() != count as usize {
            return gtk::glib::Propagation::Proceed;
        }

        let selected_row = hints_for_keys.selected_row();

        let next = if let Some(row) = selected_row {
            let current = row.index();

            let current_is_in_entry = items
                .get(current as usize)
                .is_some_and(|item| item == entry_for_keys.text().as_str());

            if !current_is_in_entry {
                // Выделенная подсказка ещё не вставлена в Entry.
                current
            } else if key == gdk::Key::Down {
                (current + 1) % count
            } else {
                (current - 1 + count) % count
            }
        } else if shift_tab || key == gdk::Key::Up {
            count - 1
        } else {
            0
        };

        let suggestion = items[next as usize].clone();
        drop(items);

        if entry_for_keys.text().as_str() != suggestion {
            suppress_for_keys.set(true);
            commands::set_command_text(&entry_for_keys, &suggestion);
        }

        let items = items_for_keys.borrow();

        if items.len() == count as usize {
            let suggestion = items[next as usize].clone();
            drop(items);

            if entry_for_keys.text().as_str() != suggestion {
                suppress_for_keys.set(true);
                commands::set_command_text(&entry_for_keys, &suggestion);
            }
        }

        if let Some(row) = hints_for_keys.row_at_index(next) {
            hints_for_keys.select_row(Some(&row));
            hints::scroll_hint_into_view(&row, &hints_for_keys, &scroll_for_keys);
        }
        gtk::glib::Propagation::Stop
    });

    command_entry.add_controller(hint_keys);

    let layout = GtkBox::new(Orientation::Vertical, 6);
    layout.append(&notebook);
    layout.append(&hints_panel);
    layout.append(&statusbar);

    install_style_css();
    layout.add_css_class("browser-dark");

    let window = ApplicationWindow::builder()
        .application(app)
        .title("w_browser")
        .default_width(1100)
        .default_height(750)
        .child(&layout)
        .build();

    let mode_for_status = Rc::clone(&mode);
    let notebook_for_status = notebook.clone();

    let statusbar_for_update = statusbar.clone();
    let status_mode_for_update = status_mode.clone();
    let status_uri_for_update = status_uri.clone();
    let status_position_for_update = status_position.clone();
    let status_tabs_for_update = status_tabs.clone();
    let status_time_for_update = status_time.clone();

    gtk::glib::timeout_add_local(Duration::from_millis(500), move || {
        // Режим и цвет строки.
        if mode_for_status.get() == InputMode::Insert {
            status_mode_for_update.set_text("--INSERT MODE--");
            statusbar_for_update.add_css_class("insert-mode");
        } else {
            status_mode_for_update.set_text("");
            statusbar_for_update.remove_css_class("insert-mode");
        }

        // Номер активной вкладки и общее число вкладок.
        let page_count = notebook_for_status.n_pages();
        let current_page = notebook_for_status.current_page();

        if let Some(current_page) = current_page {
            status_tabs_for_update.set_text(&format!(
                "[{}/{}]",
                current_page + 1,
                page_count
            ));
        } else {
            status_tabs_for_update.set_text("[0/0]");
        }

        // URL и положение прокрутки активной страницы.
        if let Some(webview) = active_webview(&notebook_for_status) {
            status_uri_for_update.set_text(
                webview.uri().as_deref().unwrap_or("")
            );

            let position_label = status_position_for_update.clone();

            crate::browser::read_scroll_position(&webview, move |position| {
                if let Some(position) = position {
                    position_label.set_text(&format!("[{position}]"));
                }
            });
        } else {
            status_uri_for_update.set_text("");
            status_position_for_update.set_text("[top]");
        }

        // Время без скобок.
        let time = gtk::glib::DateTime::now_local()
            .ok()
            .and_then(|datetime| datetime.format("%H:%M:%S").ok())
            .map(|formatted| formatted.to_string())
            .unwrap_or_default();

        status_time_for_update.set_text(&time);

        gtk::glib::ControlFlow::Continue
    });

    commands::connect_activate(
        &config_document,
        &command_entry,
        &hints,
        &notebook,
        app,
        &homepage,
        &session,
        &command_panel,
        &layout,
        &command_open,
        &bindings,
        &link_hints_active,
        &hint_letter_count,
    );
    keys::connect_keys(
        &window,
        &notebook,
        &command_entry,
        &command_panel,
        &hints_panel, // новый аргумент
        &command_open,
        &mode,
        &pending_g,
        &bindings,
        &link_hints_active,
        &hint_letter_count,
    );
    let entry_for_focus = command_entry.clone();
    let command_open_for_focus = Rc::clone(&command_open);

    window.connect_notify_local(Some("is-active"), move |window, _| {
        if window.is_active()
            && command_open_for_focus.get()
            && !entry_for_focus.has_focus()
        {
            entry_for_focus.grab_focus();
            entry_for_focus.set_position(-1);
            entry_for_focus.select_region(-1, -1);
        }
    });

    let entry_for_focus = command_entry.clone();
    let command_open_for_focus = Rc::clone(&command_open);

    window.connect_notify_local(Some("focus-widget"), move |_, _| {
        if command_open_for_focus.get() && !entry_for_focus.has_focus() {
            entry_for_focus.grab_focus();
            entry_for_focus.set_position(-1);
            entry_for_focus.select_region(-1, -1);
        }
    });

    let notebook_for_close = notebook.clone();

    window.connect_close_request(move |_| {
        commands::save_session(&notebook_for_close);
        gtk::glib::Propagation::Proceed
    });

    window.present();

    if let Some(webview) = active_webview(&notebook) {
        webview.grab_focus();
    }
}
