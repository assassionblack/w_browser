use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::gdk;
use gtk::prelude::*;
use gtk::{ApplicationWindow, Box as GtkBox, Entry, Notebook};

use crate::config::{Action, KeyBindings};
use crate::keybindings::{self, InputMode};
use crate::browser::{active_webview, scroll_webview};

use super::commands::{action_to_command, set_command_text, submit_command};

pub(super) fn connect_keys(
    window: &ApplicationWindow,
    notebook: &Notebook,
    entry: &Entry,
    command_panel: &GtkBox,
    hints_panel: &GtkBox, // добавить
    command_open: &Rc<Cell<bool>>,
    mode: &Rc<Cell<InputMode>>,
    pending_g: &Rc<Cell<bool>>,
    bindings: &Rc<RefCell<KeyBindings>>,
    link_hints_active: &Rc<Cell<bool>>,
    hint_letter_count: &Rc<Cell<u8>>,
) {
    // Перенеси сюда создание EventControllerKey и весь connect_key_pressed.
    // В конце оставь window.add_controller(keys).
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);

    let notebook_for_keys = notebook.clone();
    let bindings_for_keys = Rc::clone(bindings);
    let command_entry_for_keys = entry.clone();
    let command_panel_for_keys = command_panel.clone();
    let hints_panel_for_keys = hints_panel.clone();
    let command_open_for_keys = Rc::clone(command_open);
    let mode_for_keys = Rc::clone(mode);
    let pending_g_for_keys = Rc::clone(pending_g);
    let link_hints_active_for_keys = Rc::clone(link_hints_active);
    let hint_letter_count_for_keys = Rc::clone(hint_letter_count);

    keys.connect_key_pressed(move |_, key, _, state| {
        if key == gdk::Key::Escape {
            hints_panel_for_keys.set_visible(false);
        }
        // Перенесённое тело обработчика.
        if command_open_for_keys.get() {
            pending_g_for_keys.set(false);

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

        if link_hints_active_for_keys.get() {
            if key == gdk::Key::Escape {
                link_hints_active_for_keys.set(false);
                hint_letter_count_for_keys.set(0);
                return gtk::glib::Propagation::Proceed;
            }

            if key == gdk::Key::BackSpace {
                hint_letter_count_for_keys.set(
                    hint_letter_count_for_keys.get().saturating_sub(1),
                );
                return gtk::glib::Propagation::Proceed;
            }

            if key
                .to_unicode()
                .is_some_and(|character| character.is_ascii_alphabetic())
            {
                let count = hint_letter_count_for_keys.get() + 1;

                if count >= 2 {
                    link_hints_active_for_keys.set(false);
                    hint_letter_count_for_keys.set(0);
                } else {
                    hint_letter_count_for_keys.set(count);
                }

                return gtk::glib::Propagation::Proceed;
            }

            // Остальные клавиши в режиме меток не передаём странице.
            return gtk::glib::Propagation::Stop;
        }

        if mode_for_keys.get() == InputMode::Insert && key == gdk::Key::Escape {
            mode_for_keys.set(InputMode::Normal);

            if let Some(webview) = active_webview(&notebook_for_keys) {
                webview.grab_focus();
            }

            return gtk::glib::Propagation::Stop;
        }
        if mode_for_keys.get() == InputMode::Normal {
            let is_plain_g = key == gdk::Key::g
                && !state.contains(gdk::ModifierType::CONTROL_MASK)
                && !state.contains(gdk::ModifierType::ALT_MASK)
                && !state.contains(gdk::ModifierType::SHIFT_MASK);

            if pending_g_for_keys.get() {
                pending_g_for_keys.set(false);

                if is_plain_g {
                    if let Some(webview) = active_webview(&notebook_for_keys) {
                        scroll_webview(&webview, "window.scrollTo(0, 0)");
                    }

                    return gtk::glib::Propagation::Stop;
                }
            }

            if is_plain_g {
                pending_g_for_keys.set(true);
                return gtk::glib::Propagation::Stop;
            }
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
                Action::FocusAddress => {
                    pending_g_for_keys.set(false);
                    mode_for_keys.set(InputMode::Normal);
                    command_open_for_keys.set(true);
                    command_panel_for_keys.set_visible(true);

                    command_entry_for_keys.grab_focus();
                    set_command_text(&command_entry_for_keys, ":");
                    command_entry_for_keys.set_position(-1);
                    command_entry_for_keys.select_region(-1, -1);

                    return gtk::glib::Propagation::Stop;
                }
                Action::Open | Action::OpenNewTab => {
                    pending_g_for_keys.set(false);
                    mode_for_keys.set(InputMode::Normal);
                    command_open_for_keys.set(true);
                    command_panel_for_keys.set_visible(true);

                    let command = if action == Action::Open {
                        ":open "
                    } else {
                        ":open -t "
                    };

                    command_entry_for_keys.grab_focus();
                    set_command_text(&command_entry_for_keys, command);
                    return gtk::glib::Propagation::Stop;
                }
                Action::FocusWebview => {
                    mode_for_keys.set(InputMode::Normal);
                    command_open_for_keys.set(false);
                    command_panel_for_keys.set_visible(false);

                    if let Some(webview) = active_webview(&notebook_for_keys) {
                        webview.grab_focus();
                    }

                    return gtk::glib::Propagation::Stop;
                }
                Action::HintLinks => {
                    pending_g_for_keys.set(false);
                    submit_command(&command_entry_for_keys, "hint_links");
                    return gtk::glib::Propagation::Stop;
                }
                Action::HintLinksNewTab => {
                    pending_g_for_keys.set(false);
                    submit_command(&command_entry_for_keys, "hint_links -t");
                    return gtk::glib::Propagation::Stop;
                }
                Action::EnterInsertMode => {
                    mode_for_keys.set(InputMode::Insert);

                    if let Some(webview) = active_webview(&notebook_for_keys) {
                        webview.grab_focus();
                    }

                    return gtk::glib::Propagation::Stop;
                }
                _ => {}
            }

            if let Some(command) = action_to_command(action) {
                command_panel_for_keys.set_visible(false);
                command_open_for_keys.set(false);
                submit_command(&command_entry_for_keys, command);
                return gtk::glib::Propagation::Stop;
            }

            return gtk::glib::Propagation::Stop;
        }

        match mode_for_keys.get() {
            InputMode::Normal => gtk::glib::Propagation::Stop,
            InputMode::Insert => gtk::glib::Propagation::Proceed,
        }
    });

    window.add_controller(keys);
}
