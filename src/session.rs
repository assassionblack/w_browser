use serde::{Deserialize, Serialize};
use std::{fs, io, path::PathBuf};

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Session {
    pub tabs: Vec<String>,
    pub active_tab: usize,
}

fn session_path() -> io::Result<PathBuf> {
    let base = dirs::config_dir()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "config directory unavailable"))?;

    let dir = base.join("w_browser");
    fs::create_dir_all(&dir)?;
    Ok(dir.join("session.json"))
}

pub fn load() -> Option<Session> {
    let path = session_path().ok()?;
    let data = fs::read(path).ok()?;
    serde_json::from_slice(&data).ok()
}

pub fn save(session: &Session) -> io::Result<()> {
    let path = session_path()?;
    let temp_path = path.with_extension("json.tmp");
    let data = serde_json::to_vec_pretty(session)?;

    fs::write(&temp_path, data)?;
    fs::rename(temp_path, path)?;
    Ok(())
}
