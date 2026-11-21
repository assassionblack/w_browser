mod config;
use config::{load_config, Action};

mod keybindings;
use keybindings::InputMode;

use gtk::gdk;
use gtk::prelude::*;
use gtk::{Application, ApplicationWindow, Box as GtkBox, Button, Entry, Label, Notebook, Orientation};
use webkit6::prelude::*;
use webkit6::WebView;
use std::rc::Rc;
use std::cell::{Cell, RefCell};

fn active_webview(notebook: &Notebook) -> Option<WebView> {
    let page = notebook.nth_page(notebook.current_page())?;
    page.downcast::<WebView>().ok()
}

fn make_webview(notebook: &Notebook, address: &Entry, uri: &str) -> WebView {
    let webview = WebView::new();
    webview.set_hexpand(true);
    webview.set_vexpand(true);

    let address_for_uri = address.clone();
    let notebook_for_uri = notebook.clone();
    let webview_for_uri = webview.clone();

    webview.connect_notify_local(Some("uri"), move |view, _| {
        let is_active = active_webview(&notebook_for_uri)
            .is_some_and(|active| active == webview_for_uri);

        if is_active {
            if let Some(uri) = view.uri() {
                address_for_uri.set_text(uri.as_str());
            }
        }
    });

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

    let uri = if input.contains("://") {
        input.to_string()
    } else if input.contains('.') && !input.contains(' ') {
        format!("https://{input}")
    } else {
        format!(
            "https://duckduckgo.com/?q={}",
            input.replace(' ', "+")
        )
    };

    webview.load_uri(&uri);
}

fn build_ui(app: &Application) {
    let config = load_config().unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(1);
    });
    let homepage = config.browser.homepage.clone();
    let mode = Rc::new(Cell::new(InputMode::Normal));
    let mode_for_keys = Rc::clone(&mode);
    let bindings = Rc::new(RefCell::new(config.keys));
    let mode_label = Label::new(Some("NORMAL"));
    let address = Entry::builder()
        .placeholder_text("Адрес, поисковый запрос или :команда")
        .hexpand(true)
        .build();

    let notebook = Notebook::new();
    notebook.set_hexpand(true);
    notebook.set_vexpand(true);

    make_webview(&notebook, &address, &homepage);
    let toolbar = GtkBox::new(Orientation::Horizontal, 6);
    toolbar.append(&mode_label);
    toolbar.append(&address);

    let layout = GtkBox::new(Orientation::Vertical, 6);
    layout.append(&toolbar);
    layout.append(&notebook);

    let window = ApplicationWindow::builder()
        .application(app)
        .title("w_browser")
        .default_width(1100)
        .default_height(750)
        .child(&layout)
        .build();

    let notebook_for_switch = notebook.clone();
    let address_for_switch = address.clone();

    notebook.connect_switch_page(move |_, page, _| {
        if let Ok(webview) = page.clone().downcast::<WebView>() {
            if let Some(uri) = webview.uri() {
                address_for_switch.set_text(uri.as_str());
            }
        }

        let _ = &notebook_for_switch;
    });

    let notebook_for_address = notebook.clone();
    let address_for_commands = address.clone();
    let app_for_commands = app.clone();

    let homepage_for_commands = homepage.clone();
    address.connect_activate(move |entry| {
        let Some(webview) = active_webview(&notebook_for_address) else {
            return;
        };

        let input = entry.text().trim().to_string();

        if let Some(command_line) = input.strip_prefix(':') {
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
                "open" if !argument.is_empty() => open_input(&webview, argument),
                "tab" => {
                    make_webview(
                        &notebook_for_address,
                        &address_for_commands,
                        &homepage_for_commands,
                    );
                    notebook_for_address.set_current_page(
                        notebook_for_address.n_pages().checked_sub(1),
                    );
                }
                "help" => eprintln!(
                    "Команды: :open адрес или запрос, :back, :forward, \
                     :reload, :stop, :tab, :quit"
                ),
                _ => eprintln!("Неизвестная команда: :{command}"),
            }

            return;
        }

        open_input(&webview, &input);
    });

    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let notebook_for_keys = notebook.clone();
    let address_for_keys = address.clone();
    let window_for_keys = window.clone();

    let bindings_for_keys = Rc::clone(&bindings);
    let homepage_for_keys = homepage.clone();
    let mode_label_for_keys = mode_label.clone();

    keys.connect_key_pressed(move |_, key, _, state| {
        if mode_for_keys.get() == InputMode::Insert && key == gdk::Key::Escape {
            mode_for_keys.set(InputMode::Normal);
            mode_label_for_keys.set_text("NORMAL");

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
                    mode_label_for_keys.set_text("INSERT");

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
                    mode_for_keys.set(InputMode::Insert);
                    mode_label_for_keys.set_text("INSERT");

                    gtk::prelude::GtkWindowExt::set_focus(
                        &window_for_keys,
                        Some(&address_for_keys),
                    );
                    address_for_keys.select_region(0, -1);
                }
                Action::FocusWebview => {
                    mode_for_keys.set(InputMode::Normal);
                    mode_label_for_keys.set_text("NORMAL");

                    if let Some(webview) = active_webview(&notebook_for_keys) {
                        gtk::prelude::GtkWindowExt::set_focus(
                            &window_for_keys,
                            Some(&webview),
                        );
                    }
                }
                Action::NewTab => {
                    make_webview(
                        &notebook_for_keys,
                        &address_for_keys,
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
                Action::NextTab | Action::PreviousTab => {
                    let previous = matches!(action, Action::PreviousTab);
                    let count = notebook_for_keys.n_pages();

                    if count > 1 {
                        let current = notebook_for_keys.current_page().unwrap_or(0);
                        let next = if previous {
                            if current == 0 {
                                count - 1
                            } else {
                                current - 1
                            }
                        } else {
                            (current + 1) % count
                        };

                        notebook_for_keys.set_current_page(Some(next));
                    }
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
