use std::collections::BTreeMap;

use gtk::gdk;

use crate::config::Action;

pub fn combo(key: gdk::Key, state: gdk::ModifierType) -> String {
    let ctrl = state.contains(gdk::ModifierType::CONTROL_MASK);
    let alt = state.contains(gdk::ModifierType::ALT_MASK);
    let shift = state.contains(gdk::ModifierType::SHIFT_MASK);

    let mut name = key
        .name()
        .map(|name| name.to_string())
        .unwrap_or_default();

    if name == "ISO_Left_Tab" {
        name = "Tab".to_string();
    }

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

pub fn action_for(
    bindings: &BTreeMap<String, Action>,
    key: gdk::Key,
    state: gdk::ModifierType,
) -> Option<Action> {
    bindings.get(&combo(key, state)).copied()
}
