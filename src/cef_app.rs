use cef::*;

fn browser_window_size() -> Size {
    Size {
        width: 800,
        height: 600,
    }
}

wrap_life_span_handler! {
    struct WBrowserLifeSpanHandler;
    impl LifeSpanHandler {
        fn on_before_close(&self, _browser: Option<&mut Browser>) {
            quit_message_loop();
        }
    }
}

wrap_client! {
    struct WBrowserClient;
    impl Client {
        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(WBrowserLifeSpanHandler::new())
        }
    }
}

wrap_window_delegate! {
    struct WBrowserWindowDelegate {
        browser_view: BrowserView,
    }

    impl ViewDelegate {
        fn preferred_size(&self, _view: Option<&mut View>) -> Size {
            browser_window_size()
        }
    }

    impl PanelDelegate {}

    impl WindowDelegate {
        fn on_window_created(&self, window: Option<&mut Window>) {
            let Some(window) = window else {
                return;
            };

            let browser_view = self.browser_view.clone();
            let mut view: View = (&browser_view).into();

            window.add_child_view(Some(&mut view));
            window.show();
            view.request_focus();
        }
        fn can_close(&self, _window: Option<&mut Window>) -> std::os::raw::c_int {
            1
        }
    }
}

wrap_browser_process_handler! {
    struct WBrowserProcessHandler {
        homepage: String,
    }

    impl BrowserProcessHandler {
        fn on_context_initialized(&self) {
            let mut client = WBrowserClient::new();
            let url = CefString::from(self.homepage.as_str());
            let settings = BrowserSettings::default();

            let Some(browser_view) = browser_view_create(
                Some(&mut client),
                Some(&url),
                Some(&settings),
                None,
                None,
                None,
            ) else {
                eprintln!("CEF не создал BrowserView");
                return;
            };

            let mut window_delegate =
                WBrowserWindowDelegate::new(browser_view);

            if window_create_top_level(Some(&mut window_delegate)).is_none() {
                eprintln!("CEF не создал окно");
            }
        }
    }
}

wrap_app! {
    struct WBrowserApp {
        homepage: String,
    }

    impl App {
        fn browser_process_handler(&self) -> Option<BrowserProcessHandler> {
            Some(WBrowserProcessHandler::new(self.homepage.clone()))
        }
    }
}

pub fn new_app(homepage: String) -> App {
    WBrowserApp::new(homepage)
}
