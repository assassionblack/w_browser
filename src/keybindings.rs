use std::collections::BTreeMap;

use gtk::gdk;

use crate::config::Action;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputMode {
    Normal,
    Insert
}
pub fn combo(key: gdk::Key, state: gdk::ModifierType) -> String {
    if key == gdk::Key::colon {
        return ":".to_string();
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use gtk::gdk::ModifierType;

    #[test]
    fn formats_control_letter() {
        assert_eq!(
            combo(gdk::Key::l, ModifierType::CONTROL_MASK),
            "Ctrl+l"
        );
    }

    #[test]
    fn normalizes_shift_tab() {
        assert_eq!(
            combo(
                gdk::Key::ISO_Left_Tab,
                ModifierType::CONTROL_MASK | ModifierType::SHIFT_MASK,
            ),
            "Ctrl+Shift+Tab"
        );
    }

    #[test]
    fn resolves_action_from_bindings() {
        let bindings = BTreeMap::from([
            ("Ctrl+l".to_string(), Action::FocusAddress),
        ]);

        assert!(matches!(
            action_for(&bindings, gdk::Key::l, ModifierType::CONTROL_MASK),
            Some(Action::FocusAddress)
        ));
    }
}
