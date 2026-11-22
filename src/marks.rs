use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

fn marks_dir() -> Result<PathBuf, String> {
    let config_dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME")
                .map(|home| PathBuf::from(home).join(".config"))
        })
        .ok_or_else(|| "Не удалось определить каталог конфигурации".to_string())?;

    let dir = config_dir.join("w_browser");
    fs::create_dir_all(&dir)
        .map_err(|error| format!("Не удалось создать {}: {error}", dir.display()))?;

    Ok(dir)
}

pub fn add_bookmark(uri: &str, title: &str) -> Result<(), String> {
    let path = marks_dir()?.join("bookmarks");
    let uri = uri.replace(['\n', '\r'], "");
    let title = title.replace(['\n', '\r'], " ");

    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|error| format!("Не удалось открыть {}: {error}", path.display()))?;

    writeln!(file, "{uri} {title}")
        .map_err(|error| format!("Не удалось записать {}: {error}", path.display()))
}

pub fn set_quickmark(name: &str, uri: &str) -> Result<(), String> {
    let name = name.trim();

    let path = marks_dir()?.join("quickmarks");
    let mut entries = read_quickmarks()?;
    entries.retain(|(existing_name, _)| existing_name != name);
    entries.push((name.to_string(), uri.replace(['\n', '\r'], "")));

    let contents = entries
        .iter()
        .map(|(name, uri)| format!("{name} {uri}"))
        .collect::<Vec<_>>()
        .join("\n");

    fs::write(&path, contents)
        .map_err(|error| format!("Не удалось записать {}: {error}", path.display()))
}

pub fn get_quickmark(name: &str) -> Result<Option<String>, String> {
    Ok(read_quickmarks()?
        .into_iter()
        .find(|(entry_name, _)| entry_name == name)
        .map(|(_, uri)| uri))
}

fn read_quickmarks() -> Result<Vec<(String, String)>, String> {
    let path = marks_dir()?.join("quickmarks");
    let contents = match fs::read_to_string(&path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Vec::new());
        }
        Err(error) => {
            return Err(format!("Не удалось прочитать {}: {error}", path.display()));
        }
    };

    Ok(contents
        .lines()
        .filter_map(|line| {
            let (name, uri) = line.rsplit_once(' ')?;
            Some((name.to_string(), uri.trim().to_string()))
        })
        .collect())
}

pub fn list_bookmarks() -> Result<Vec<(String, String)>, String> {
    let path = marks_dir()?.join("bookmarks");
    let contents = match fs::read_to_string(&path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Vec::new());
        }
        Err(error) => {
            return Err(format!("Не удалось прочитать {}: {error}", path.display()));
        }
    };

    Ok(contents
        .lines()
        .filter_map(|line| {
            let (uri, title) = line.split_once(' ')?;
            Some((uri.trim().to_string(), title.trim().to_string()))
        })
        .collect())
}

pub fn list_quickmarks() -> Result<Vec<(String, String)>, String> {
    read_quickmarks()
}
