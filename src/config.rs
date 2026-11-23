use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    FocusAddress,
    FocusWebview,
    EnterInsertMode,
    NewTab,
    CloseTab,
    NextTab,
    PreviousTab,
    Back,
    Forward,
    Reload,
    ReloadConfig,
    Home,
    Open,
    OpenNewTab,
    ScrollDown,
    ScrollUp,
    ScrollLeft,
    ScrollRight,
    PageDown,
    PageUp,
    HalfPageDown,
    HalfPageUp,
    ScrollToTop,
    ScrollToBottom,
    HintLinks,
    HintLinksNewTab,
}

#[derive(Debug, Default, Deserialize)]
pub struct KeyBindings {
    #[serde(default)]
    pub normal: BTreeMap<String, Action>,
    #[serde(default)]
    pub insert: BTreeMap<String, Action>,
}

#[derive(Debug, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub browser: BrowserConfig,
    #[serde(default)]
    pub keys: KeyBindings,
}

#[derive(Debug, Deserialize)]
pub struct BrowserConfig {
    #[serde(default = "default_homepage")]
    pub homepage: String,

    #[serde(default)]
    pub proxy: Option<String>,
}

impl Default for BrowserConfig {
    fn default() -> Self {
        Self {
            homepage: default_homepage(),
            proxy: None,
        }
    }
}

fn default_homepage() -> String {
    "https://duckduckgo.com".to_string()
}

pub fn load_config() -> Result<Config, String> {
    let config_dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .map(|home| PathBuf::from(home).join(".config"))
        })
        .ok_or_else(|| "Не удалось определить каталог конфигурации".to_string())?;

    let path = config_dir.join("w_browser/config.toml");

    let text = fs::read_to_string(&path)
        .map_err(|error| format!("Не удалось прочитать {}: {error}", path.display()))?;

    toml::from_str(&text)
        .map_err(|error| format!("Ошибка в {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn homepage_has_default_when_browser_section_is_missing() {
        let config: Config = toml::from_str(
            r#"
            [keys]
            "Ctrl+l" = "focus_address"
            "#,
        )
        .expect("конфиг должен разобратьcя");

        assert_eq!(config.browser.homepage, default_homepage());
    }

    #[test]
    fn rejects_unknown_action() {
        let result = toml::from_str::<Config>(
            r#"
            [keys]
            "Ctrl+l" = "focus_adress"
            "#,
        );

        assert!(result.is_err());
    }
}
