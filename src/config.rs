use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use toml_edit::{value, DocumentMut, Item, Table};

pub struct ConfigDocument {
    path: PathBuf,
    document: DocumentMut,
}

impl ConfigDocument {
    pub fn setting_paths(&self) -> Vec<String> {
        let mut paths = Vec::new();

        if let Some(browser) = self.document.get("browser").and_then(Item::as_table) {
            for key in browser.iter().map(|(key, _)| key) {
                paths.push(format!("browser.{key}"));
            }
        }

        if let Some(keys) = self.document.get("keys").and_then(Item::as_table) {
            for mode in ["normal", "insert"] {
                if let Some(bindings) = keys.get(mode).and_then(Item::as_table) {
                    for key in bindings.iter().map(|(key, _)| key) {
                    paths.push(format!("keys.{mode}.{key}"));
                    }
                }
            }
        }

        paths.sort();
        paths
    }
    pub fn load() -> Result<(Config, Self), String> {
        let path = config_path()?;
        let text = fs::read_to_string(&path)
            .map_err(|error| format!("Не удалось прочитать {}: {error}", path.display()))?;

        let document = text
            .parse::<DocumentMut>()
            .map_err(|error| format!("Ошибка в {}: {error}", path.display()))?;

        let config = toml::from_str(&document.to_string())
            .map_err(|error| format!("Ошибка в {}: {error}", path.display()))?;

        Ok((config, Self { path, document }))
    }

    /// Меняет строковое значение по TOML-пути, например
    /// `browser.homepage` или `keys.normal.f`.
    pub fn set_string(&mut self, path: &[&str], new_value: &str) -> Result<(), String> {
        let Some((leaf, parents)) = path.split_last() else {
            return Err("Не указан путь настройки".to_string());
        };

        let mut candidate = self.document.clone();
        let mut table = candidate.as_table_mut();

        for segment in parents {
            let item = table
                .entry(*segment)
                .or_insert_with(|| Item::Table(Table::new()));

            table = item.as_table_mut().ok_or_else(|| {
                format!("`{segment}` в пути настройки не является таблицей")
            })?;
        }

        table.insert(*leaf, value(new_value));

        // Проверяем весь документ до принятия изменения.
        toml::from_str::<Config>(&candidate.to_string())
            .map_err(|error| format!("Новое значение не подходит конфигурации: {error}"))?;

        self.document = candidate;
        Ok(())
    }

    pub fn save(&self) -> Result<(), String> {
        let parent = self.path.parent()
            .ok_or_else(|| "Не удалось определить каталог конфигурации".to_string())?;

        fs::create_dir_all(parent)
            .map_err(|error| format!("Не удалось создать каталог конфигурации: {error}"))?;

        let temp_path = self.path.with_extension("toml.tmp");
        fs::write(&temp_path, self.document.to_string())
            .map_err(|error| format!("Не удалось записать временный конфиг: {error}"))?;

        fs::rename(&temp_path, &self.path)
            .map_err(|error| format!("Не удалось заменить конфиг: {error}"))
    }

    pub fn config(&self) -> Result<Config, String> {
        toml::from_str(&self.document.to_string())
            .map_err(|error| format!("Ошибка конфигурации: {error}"))
    }
}

fn config_path() -> Result<PathBuf, String> {
    let config_dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config"))
        })
        .ok_or_else(|| "Не удалось определить каталог конфигурации".to_string())?;

    Ok(config_dir.join("w_browser/config.toml"))
}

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
    Quit,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct KeyBindings {
    #[serde(default)]
    pub normal: BTreeMap<String, Action>,
    #[serde(default)]
    pub insert: BTreeMap<String, Action>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub browser: BrowserConfig,
    #[serde(default)]
    pub keys: KeyBindings,
}


#[derive(Debug, Clone, Deserialize)]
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
