use gtk::gio;
use gtk::prelude::*;
use gtk::{Box as GtkBox, Button, Label, Notebook, Orientation};
use webkit6::prelude::*;
use webkit6::{NetworkSession, WebView};

pub(crate) fn active_webview(notebook: &Notebook) -> Option<WebView> {
    let page = notebook.nth_page(notebook.current_page())?;
    page.downcast::<WebView>().ok()
}

fn encode_search_query(input: &str) -> String {
    let mut encoded = String::new();

    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                encoded.push(byte as char);
            }
            b' ' => encoded.push('+'),
            _ => {
                use std::fmt::Write;
                write!(&mut encoded, "%{byte:02X}")
                    .expect("запись в String не должна завершаться ошибкой");
            }
        }
    }

    encoded
}

pub(crate) fn input_to_uri(input: &str) -> String {
    let input = input.trim();

    if input.contains("://") {
        input.to_string()
    } else if input.contains('.') && !input.contains(' ') {
        format!("https://{input}")
    } else {
        format!(
            "https://duckduckgo.com/?q={}",
            encode_search_query(input)
        )
    }
}

pub(crate) fn make_webview(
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

pub(crate) fn scroll_webview(webview: &WebView, script: &str) {
    webview.evaluate_javascript(
        script,
        None,
        None,
        None::<&gio::Cancellable>,
        |_| {},
    );
}

pub(crate) fn switch_tab(notebook: &Notebook, previous: bool) {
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

