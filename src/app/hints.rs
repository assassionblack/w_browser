use gtk::prelude::*;
use gtk::{Box as GtkBox, Label, ListBox, Orientation};

pub(super) const COMMANDS: &[&str] = &[
    ":back",
    ":bookmark",
    ":close",
    ":forward",
    ":half-page-down",
    ":half-page-up",
    ":help",
    ":home",
    ":open",
    ":page-down",
    ":page-up",
    ":proxy",
    ":quit",
    ":quickmark",
    ":reload",
    ":reload-config",
    ":scroll-bottom",
    ":scroll-down",
    ":scroll-left",
    ":scroll-right",
    ":scroll-top",
    ":scroll-up",
    ":stop",
    ":tab",
    ":tab-next",
    ":tab-prev",
];

pub(super) fn command_from_hint_row(row: &gtk::ListBoxRow) -> Option<String> {
    let row_box = row.child()?.downcast::<GtkBox>().ok()?;
    let command_label = row_box.first_child()?.downcast::<Label>().ok()?;
    Some(command_label.text().to_string())
}

pub(super) fn append_hint(hints: &ListBox, text: &str) {
    let row = GtkBox::new(Orientation::Horizontal, 12);
    let label = Label::new(Some(text));
    label.set_halign(gtk::Align::Start);
    label.set_hexpand(true);
    row.append(&label);
    hints.append(&row);
}

pub(super) fn scroll_hint_into_view(
    row: &gtk::ListBoxRow,
    hints: &gtk::ListBox,
    scroll: &gtk::ScrolledWindow,
) {
    let Some(bounds) = row.compute_bounds(hints) else {
        return;
    };

    let adjustment = scroll.vadjustment();
    let top = bounds.y() as f64;
    let bottom = top + bounds.height() as f64;
    let visible_top = adjustment.value();
    let page_size = adjustment.page_size();
    let visible_bottom = visible_top + page_size;

    let target = if top < visible_top {
        top
    } else if bottom > visible_bottom {
        bottom - page_size
    } else {
        return;
    };

    let max_value = (adjustment.upper() - page_size).max(adjustment.lower());
    adjustment.set_value(target.clamp(adjustment.lower(), max_value));
}
