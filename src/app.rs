mod commands;
mod hints;
mod keys;

use crate::browser::{
    active_webview, make_webview
};
use crate::config::{load_config, Action};
use crate::keybindings::InputMode;
use crate::marks;

use gtk::gdk;
use gtk::prelude::*;
use gtk::{Application, ApplicationWindow, Box as GtkBox, Entry, Label, Notebook, Orientation};
use webkit6::{NetworkProxyMode, NetworkProxySettings, NetworkSession};
use std::rc::Rc;
use std::cell::{Cell, RefCell};
use std::time::Duration;

pub(crate) fn build_ui(app: &Application) {
    let config = load_config().unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(1);
    });
    let homepage = Rc::new(RefCell::new(config.browser.homepage.clone()));
    let mode = Rc::new(Cell::new(InputMode::Normal));
    let command_open = Rc::new(Cell::new(false));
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

    make_webview(&notebook, &session, &homepage.borrow());

    let command_entry = Entry::builder()
        .placeholder_text("Введите команду")
        .hexpand(true)
        .build();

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

    let hints_for_changed = hints.clone();
    let bindings_for_hints = Rc::clone(&bindings);

    let items_for_changed = Rc::clone(&hint_items);
    let index_for_changed = Rc::clone(&hint_index);
    let suppress_for_changed = Rc::clone(&suppress_hint_refresh);
    command_entry.connect_changed(move |entry| {
        // Tab меняет только текст Entry: список и порядок вариантов сохраняются.
        if suppress_for_changed.replace(false) {
            return;
        }

        items_for_changed.borrow_mut().clear();
        index_for_changed.set(0);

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
        for command in hints::COMMANDS {
            if !command.starts_with(&command_part) {
                continue;
            }

            items_for_changed
                .borrow_mut()
                .push((*command).to_string());

            let wanted_actions = if *command == "open" {
                vec![Action::Open, Action::OpenNewTab]
            } else {
                commands::action_for_command(command)
                    .into_iter()
                    .collect()
            };

            let key = bindings
                .normal
                .iter()
                .filter_map(|(key, action)| {
                    wanted_actions.contains(action).then_some(key.as_str())
                })
                .collect::<Vec<_>>()
                .join(", ");
 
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

        let command_line = text
            .strip_prefix(':')
            .unwrap_or(text.as_str())
            .trim_start();

        let is_open_command = command_line == "o"
            || command_line == "O"
            || command_line == "open"
            || command_line.starts_with("open ");

        if is_open_command {
            if let Ok(bookmarks) = marks::list_bookmarks() {
                for (uri, _title) in bookmarks {
                    let suggestion = format!("open {uri}");
                    items_for_changed.borrow_mut().push(suggestion.clone());
                    hints::append_hint(&hints_for_changed, &suggestion);
                }
            }

            if let Ok(quickmarks) = marks::list_quickmarks() {
                for (name, _uri) in quickmarks {
                    let suggestion = format!("open -t {name}");
                    items_for_changed.borrow_mut().push(suggestion.clone());
                    hints::append_hint(&hints_for_changed, &suggestion);
                }
            }
        }


        if let Some(row) = hints_for_changed.row_at_index(0) {
            hints_for_changed.select_row(Some(&row));
        }
    });

    let hint_keys = gtk::EventControllerKey::new();
    let hints_for_keys = hints.clone();
    let entry_for_keys = command_entry.clone();
    let items_for_keys = Rc::clone(&hint_items);
    let index_for_keys = Rc::clone(&hint_index);
    let suppress_for_keys = Rc::clone(&suppress_hint_refresh);
    let scroll_for_keys = hints_scroll.clone();

    hint_keys.connect_key_pressed(move |_, key, _, _| {
        if key == gdk::Key::Tab {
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

            let next = (current + 1) % count;

            let items = items_for_keys.borrow();
            if items.len() != count {
                return gtk::glib::Propagation::Proceed;
            }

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

        if key != gdk::Key::Up && key != gdk::Key::Down {
            return gtk::glib::Propagation::Proceed;
        }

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

        let next = if key == gdk::Key::Down {
            (current + 1) % count
        } else {
            (current - 1 + count) % count
        };

        if let Some(row) = hints_for_keys.row_at_index(next as i32) {
            hints_for_keys.select_row(Some(&row));
            hints::scroll_hint_into_view(&row, &hints_for_keys, &scroll_for_keys);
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

    commands::connect_activate(
        &command_entry,
        &hints,
        &notebook,
        app,
        &homepage,
        &session,
        &command_panel,
        &command_open,
        &bindings,
    );
    keys::connect_keys(
        &window,
        &notebook,
        &command_entry,
        &command_panel,
        &command_open,
        &mode,
        &pending_g,
        &bindings,
    );
    window.present();

    if let Some(webview) = active_webview(&notebook) {
        webview.grab_focus();
    }
}
