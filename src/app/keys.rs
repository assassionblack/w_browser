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
    command_open: &Rc<Cell<bool>>,
    mode: &Rc<Cell<InputMode>>,
    pending_g: &Rc<Cell<bool>>,
    bindings: &Rc<RefCell<KeyBindings>>,
) {
    // Перенеси сюда создание EventControllerKey и весь connect_key_pressed.
    // В конце оставь window.add_controller(keys).
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);

    let notebook_for_keys = notebook.clone();
    let bindings_for_keys = Rc::clone(bindings);
    let command_entry_for_keys = entry.clone();
    let command_panel_for_keys = command_panel.clone();
    let command_open_for_keys = Rc::clone(command_open);
    let mode_for_keys = Rc::clone(mode);
    let pending_g_for_keys = Rc::clone(pending_g);

    keys.connect_key_pressed(move |_, key, _, state| {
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
                    set_command_text(&command_entry_for_keys, ":");
                    command_entry_for_keys.grab_focus();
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
