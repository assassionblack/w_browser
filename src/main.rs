mod app;
mod session;
mod browser;
mod config;
mod keybindings;
mod marks;
mod history;

use gtk::Application;
use gtk::prelude::*;

fn main() {
    let app = Application::builder()
        .application_id("local.w_browser")
        .build();

    app.connect_activate(app::build_ui);
    app.run();
}
