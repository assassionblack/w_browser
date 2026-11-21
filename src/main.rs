use gtk::gdk;
use gtk::prelude::*;
use gtk::{Application, ApplicationWindow, Box as GtkBox, Button, Entry, Label, Notebook, Orientation};
use webkit6::prelude::*;
use webkit6::WebView;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Action {
    Home,
    FocusAddress,
    FocusWebview,
    NewTab,
    CloseTab,
    NextTab,
    PreviousTab,
    Back,
    Forward,
    Reload,
    ReloadConfig,
}
#[derive(Debug, Deserialize)]
struct Config {
    #[serde(default)]
    browser: BrowserConfig,
    keys: BTreeMap<String, Action>,
}

#[derive(Debug, Deserialize)]
struct BrowserConfig {
    #[serde(default = "default_homepage")]
    homepage: String,
}

impl Default for BrowserConfig {
    fn default() -> Self {
        Self {
            homepage: default_homepage(),
        }
    }
}

fn default_homepage() -> String {
    "https://duckduckgo.com".to_string()
}
fn load_config() -> Config {
    let config_dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .map(|home| PathBuf::from(home).join(".config"))
        })
        .expect("Не удалось определить каталог конфигурации");

    let path = config_dir.join("w_browser/config.toml");
    let text = fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("Не удалось прочитать {}", path.display()));

    toml::from_str(&text)
        .unwrap_or_else(|error| panic!("Ошибка в {}: {error}", path.display()))
}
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

fn key_combo(key: gdk::Key, state: gdk::ModifierType) -> String {
    let ctrl = state.contains(gdk::ModifierType::CONTROL_MASK);
    let alt = state.contains(gdk::ModifierType::ALT_MASK);
    let shift = state.contains(gdk::ModifierType::SHIFT_MASK);

    let mut name = key
        .name()
        .map(|name| name.to_string())
        .unwrap_or_default();

    // GTK может передать Shift+Tab как ISO_Left_Tab.
    if name == "ISO_Left_Tab" {
        name = "Tab".to_string();
    }

    // Буквы и цифры в конфиге записываем в нижнем регистре.
    if name.len() == 1 {
        name.make_ascii_lowercase();
    }

    let mut parts = Vec::new();
    if ctrl {
        parts.push("Ctrl");
    }
    if alt {
        parts.push("Alt");
    }
    if shift {
        parts.push("Shift");
    }
    parts.push(&name);

    parts.join("+")
}

fn build_ui(app: &Application) {
    let config = load_config();
    let homepage = config.browser.homepage.clone();
    let bindings = Rc::new(RefCell::new(config.keys));
    let address = Entry::builder()
        .placeholder_text("Адрес, поисковый запрос или :команда")
        .hexpand(true)
        .build();

    let notebook = Notebook::new();
    notebook.set_hexpand(true);
    notebook.set_vexpand(true);

    make_webview(&notebook, &address, &homepage);

    let toolbar = GtkBox::new(Orientation::Horizontal, 6);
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

    keys.connect_key_pressed(move |_, key, _, state| {
        let combo = key_combo(key, state);

        let action = bindings_for_keys.borrow().get(&combo).copied();

        if let Some(action) = action {
            match action {
                Action::Home => {
                    if let Some(webview) = active_webview(&notebook_for_keys) {
                        webview.load_uri(&homepage_for_keys);
                    }
                }
                Action::FocusAddress => {
                    gtk::prelude::GtkWindowExt::set_focus(
                        &window_for_keys,
                        Some(&address_for_keys),
                    );
                    address_for_keys.select_region(0, -1);
                }
                Action::FocusWebview => {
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
                Action::ReloadConfig => {
                    let updated = load_config();
                    *bindings_for_keys.borrow_mut() = updated.keys;
                    eprintln!("Конфигурация клавиш перечитана");
                }
            }

            return gtk::glib::Propagation::Stop;
        }

        gtk::glib::Propagation::Proceed
    });

    window.add_controller(keys);
    window.present();
}

fn main() {
    let app = Application::builder()
        .application_id("local.w_browser")
        .build();

    app.connect_activate(build_ui);
    app.run();
}
