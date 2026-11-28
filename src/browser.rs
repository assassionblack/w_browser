use gtk::gio;
use gtk::prelude::*;
use gtk::{Box as GtkBox, Button, Label, Notebook, Orientation};
use webkit6::prelude::*;
use webkit6::{LoadEvent, NetworkSession, WebView};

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

    setup_webview(notebook, session, &webview);
    webview.load_uri(uri);

    webview
}

fn make_related_webview(
    notebook: &Notebook,
    session: &NetworkSession,
    parent: &WebView,
) -> WebView {
    // Важно: popup-WebView создаётся связанным с исходным,
    // а не как независимый WebView с network_session.
    let webview = WebView::builder()
        .related_view(parent)
        .build();

    setup_webview(notebook, session, &webview);
    webview
}

fn setup_webview(
    notebook: &Notebook,
    session: &NetworkSession,
    webview: &WebView,
) {
    webview.set_hexpand(true);
    webview.set_vexpand(true);

    let tab_label = Label::new(Some("Новая вкладка"));
    let close_button = Button::with_label("×");
    close_button.set_has_frame(false);

    let tab_header = GtkBox::new(Orientation::Horizontal, 6);
    tab_header.append(&tab_label);
    tab_header.append(&close_button);

    notebook.append_page(webview, Some(&tab_header));
    notebook.set_tab_reorderable(webview, true);

    let tab_label_for_title = tab_label.clone();
    webview.connect_notify_local(Some("title"), move |view, _| {
        if let Some(title) = view.title() {
            tab_label_for_title.set_text(title.as_str());
        }
    });
    
    webview.connect_load_changed(|view, event| {
        if event != LoadEvent::Finished {
            return;
        }

        let Some(uri) = view.uri() else {
            return;
        };

        let title = view.title();

        if let Err(error) = crate::history::record(
            uri.as_str(),
            title.as_deref(),
        ) {
            eprintln!("Не удалось записать посещение в историю: {error}");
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

    let notebook_for_create = notebook.clone();
    let session_for_create = session.clone();

    webview.connect_create(move |parent, _| {
        let child = make_related_webview(
            &notebook_for_create,
            &session_for_create,
            parent,
        );

        notebook_for_create.set_current_page(
            notebook_for_create.n_pages().checked_sub(1),
        );

        Some(child.into())
    });
    if let Some(manager) = session.website_data_manager() {
    eprintln!("ephemeral: {}", manager.is_ephemeral());
    eprintln!("base data directory: {:?}", manager.base_data_directory());
    eprintln!("base cache directory: {:?}", manager.base_cache_directory());
} else {
    eprintln!("У сессии нет WebsiteDataManager");
}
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

pub(crate) fn read_scroll_position(
    webview: &WebView,
    callback: impl FnOnce(Option<String>) + 'static,
) {
    let script = r#"
        (() => {
            const el = document.scrollingElement;
            if (!el) return "top";

            const maxScroll = el.scrollHeight - window.innerHeight;
            if (maxScroll <= 1 || el.scrollTop <= 1) return "top";
            if (el.scrollTop + window.innerHeight >= el.scrollHeight - 1) {
                return "bottom";
            }

            return Math.round((el.scrollTop / maxScroll) * 100) + "%";
        })()
    "#;

    webview.evaluate_javascript(
        script,
        None,
        None,
        None::<&gio::Cancellable>,
        move |result| {
            let position = result.ok().map(|value| value.to_string());
            callback(position);
        },
    );
}

pub(crate) fn start_link_hints(webview: &WebView, new_tab: bool) {
    let new_tab_js = if new_tab { "true" } else { "false" };

    let script = format!(
        r##"
        (() => {{
            const KEY = "__wBrowserLinkHints";
            const previous = window[KEY];
            if (previous && previous.cleanup) previous.cleanup();

            const newTab = {new_tab_js};
            const alphabet = "abcdefghijklmnopqrstuvwxyz";
            const links = [...document.querySelectorAll("a[href]")].filter((link) => {{
                const rect = link.getBoundingClientRect();
                return rect.width > 0 && rect.height > 0 &&
                    rect.bottom > 0 && rect.right > 0 &&
                    rect.top < window.innerHeight && rect.left < window.innerWidth;
            }}).slice(0, 676);

            const labels = links.map((link, index) => {{
                const label = alphabet[Math.floor(index / 26)] + alphabet[index % 26];
                const element = document.createElement("div");
                const displayLabel = newTab ? label.toUpperCase() : label;

                const firstLetter = document.createElement("span");
                firstLetter.textContent = displayLabel[0];

                const secondLetter = document.createElement("span");
                secondLetter.textContent = displayLabel[1];

                element.append(firstLetter, secondLetter);

                Object.assign(element.style, {{
                    position: "fixed",
                    zIndex: "2147483647",
                    padding: "2px 4px",
                    border: "1px solid #222",
                    borderRadius: "3px",
                    background: newTab ? "#ffd54f" : "#fff176",
                    color: "#111",
                    font: "bold 13px monospace",
                    lineHeight: "16px",
                    pointerEvents: "none"
                }});
                document.documentElement.appendChild(element);
                return {{ link, label, element, firstLetter }};
            }});

            let prefix = "";

            function update() {{
                for (const item of labels) {{
                    const matches = item.label.startsWith(prefix);

                    item.element.style.display = matches ? "block" : "none";
                    item.firstLetter.style.opacity =
                        prefix.length === 1 && matches ? "0.45" : "1";
                }}
            }}

            function reposition() {{
                for (const item of labels) {{
                    const rect = item.link.getBoundingClientRect();
                    item.element.style.left = Math.max(0, rect.left) + "px";
                    item.element.style.top = Math.max(0, rect.top) + "px";
                }}
            }}

            function cleanup() {{
                document.removeEventListener("keydown", onKeyDown, true);
                window.removeEventListener("scroll", reposition, true);
                window.removeEventListener("resize", reposition);
                for (const item of labels) item.element.remove();
                delete window[KEY];
            }}

            function onKeyDown(event) {{
                if (event.key === "Escape") {{
                    event.preventDefault();
                    event.stopPropagation();
                    cleanup();
                    return;
                }}

                if (event.key === "Backspace") {{
                    event.preventDefault();
                    event.stopPropagation();
                    prefix = prefix.slice(0, -1);
                    update();
                    return;
                }}

                if (!/^[a-z]$/i.test(event.key)) return;

                event.preventDefault();
                event.stopPropagation();
                prefix += event.key.toLowerCase();

                if (prefix.length === 1) {{
                    update();
                    return;
                }}

                const selected = labels.find((item) => item.label === prefix);
                cleanup();

                if (selected) {{
                    const url = selected.link.href;
                    if (newTab) window.open(url, "_blank");
                    else window.location.href = url;
                }} else {{
                    prefix = "";
                }}
            }}

            window[KEY] = {{ cleanup }};
            document.addEventListener("keydown", onKeyDown, true);
            window.addEventListener("scroll", reposition, true);
            window.addEventListener("resize", reposition);
            reposition();
            update();
        }})();
        "##
    );

    scroll_webview(webview, &script);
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

