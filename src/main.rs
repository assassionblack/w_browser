use gtk::gdk;
use gtk::prelude::*;
use gtk::{Application, ApplicationWindow, Box as GtkBox, Entry, Label, Notebook, Orientation};
use webkit6::prelude::*;
use webkit6::WebView;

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
    notebook.append_page(&webview, Some(&tab_label));

    let tab_label_for_title = tab_label.clone();
    webview.connect_notify_local(Some("title"), move |view, _| {
        if let Some(title) = view.title() {
            tab_label_for_title.set_text(title.as_str());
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
    let address = Entry::builder()
        .placeholder_text("Адрес, поисковый запрос или :команда")
        .hexpand(true)
        .build();

    let notebook = Notebook::new();
    notebook.set_hexpand(true);
    notebook.set_vexpand(true);

    make_webview(&notebook, &address, "https://duckduckgo.com");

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
                        "https://duckduckgo.com",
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

    keys.connect_key_pressed(move |_, key, _, state| {
        let ctrl = state.contains(gdk::ModifierType::CONTROL_MASK);
        if ctrl && (key == gdk::Key::Tab || key == gdk::Key::ISO_Left_Tab) {
            let count = notebook_for_keys.n_pages();

            if count > 1 {
                let current = notebook_for_keys.current_page().unwrap_or(0);
                let previous = state.contains(gdk::ModifierType::SHIFT_MASK);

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

            return gtk::glib::Propagation::Stop;
        }
         
        if ctrl && key == gdk::Key::l {
            gtk::prelude::GtkWindowExt::set_focus(
                &window_for_keys,
                Some(&address_for_keys),
            );
            address_for_keys.select_region(0, -1);
            return gtk::glib::Propagation::Stop;
        }

        if ctrl && key == gdk::Key::t {
            make_webview(
                &notebook_for_keys,
                &address_for_keys,
                "https://duckduckgo.com",
            );
            notebook_for_keys.set_current_page(
                notebook_for_keys.n_pages().checked_sub(1),
            );
            return gtk::glib::Propagation::Stop;
        }

        if ctrl && key == gdk::Key::w {
            if let Some(page) = notebook_for_keys.current_page() {
                if notebook_for_keys.n_pages() > 1 {
                    notebook_for_keys.remove_page(Some(page));
                }
            }
            return gtk::glib::Propagation::Stop;
        }

        if key == gdk::Key::Escape {
            if let Some(webview) = active_webview(&notebook_for_keys) {
                gtk::prelude::GtkWindowExt::set_focus(
                    &window_for_keys,
                    Some(&webview),
                );
            }
            return gtk::glib::Propagation::Stop;
        }

        if let Some(webview) = active_webview(&notebook_for_keys) {
            if state.contains(gdk::ModifierType::ALT_MASK)
                && key == gdk::Key::Left
            {
                webview.go_back();
                return gtk::glib::Propagation::Stop;
            }

            if state.contains(gdk::ModifierType::ALT_MASK)
                && key == gdk::Key::Right
            {
                webview.go_forward();
                return gtk::glib::Propagation::Stop;
            }

            if ctrl && key == gdk::Key::r {
                webview.reload();
                return gtk::glib::Propagation::Stop;
            }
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
