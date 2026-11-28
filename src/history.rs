use rusqlite::{params, Connection};
use std::error::Error;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

type HistoryResult<T> = Result<T, Box<dyn Error>>;

#[derive(Debug)]
pub(crate) struct Visit {
    pub date: String,
    pub url: String,
    pub title: String,
    pub visited_at: i64,
}

fn database_path() -> HistoryResult<PathBuf> {
    let base = dirs::data_local_dir()
        .ok_or("не удалось определить каталог пользовательских данных")?;

    let directory = base.join("w_browser");
    fs::create_dir_all(&directory)?;

    Ok(directory.join("history.sqlite3"))
}

fn open_database() -> HistoryResult<Connection> {
    let connection = Connection::open(database_path()?)?;

    connection.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS visits (
            id         INTEGER PRIMARY KEY,
            url        TEXT NOT NULL,
            title      TEXT NOT NULL,
            visited_at INTEGER NOT NULL
        );

        CREATE INDEX IF NOT EXISTS visits_visited_at
            ON visits (visited_at DESC);
        ",
    )?;

    Ok(connection)
}

pub(crate) fn record(url: &str, title: Option<&str>) -> HistoryResult<()> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Ok(());
    }

    let visited_at = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64;
    let title = title.filter(|value| !value.trim().is_empty()).unwrap_or(url);

    open_database()?.execute(
        "INSERT INTO visits (url, title, visited_at) VALUES (?1, ?2, ?3)",
        params![url, title, visited_at],
    )?;

    Ok(())
}

pub(crate) fn list() -> HistoryResult<Vec<Visit>> {
    let connection = open_database()?;

    let mut statement = connection.prepare(
        "
        SELECT
            strftime('%Y-%m-%d', visited_at, 'unixepoch', 'localtime'),
            url,
            title,
            visited_at
        FROM visits
        ORDER BY visited_at DESC, id DESC
        ",
    )?;

    let rows = statement.query_map([], |row| {
        Ok(Visit {
            date: row.get(0)?,
            url: row.get(1)?,
            title: row.get(2)?,
            visited_at: row.get(3)?,
        })
    })?;

    rows.collect::<Result<Vec<_>, _>>()
        .map_err(Into::into)
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub(crate) fn render_html() -> HistoryResult<String> {
    let visits = list()?;

    let mut html = String::from(
        r#"<!doctype html>
<html lang="ru">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>История</title>
<style>
body { max-width: 900px; margin: 2em auto; padding: 0 1em;
       font: 16px sans-serif; background: #202124; color: #e8eaed; }
h1 { font-size: 1.6em; }
h2 { margin-top: 1.8em; border-bottom: 1px solid #555; padding-bottom: .3em; }
article { margin: .8em 0; }
a { color: #8ab4f8; text-decoration: none; }
a:hover { text-decoration: underline; }
.url { display: block; color: #aaa; font-size: .85em; overflow-wrap: anywhere; }
</style>
</head>
<body>
<h1>История</h1>
"#,
    );

    let mut current_date: Option<&str> = None;

    for visit in &visits {
        if current_date != Some(visit.date.as_str()) {
            if current_date.is_some() {
                html.push_str("</section>");
            }

            let date = escape_html(&visit.date);
            html.push_str(&format!("<section><h2>{date}</h2>"));
            current_date = Some(visit.date.as_str());
        }

        let title = escape_html(&visit.title);
        let url = escape_html(&visit.url);

        html.push_str(&format!(
            "<article><a href=\"{url}\">{title}</a>\
             <span class=\"url\">{url}</span></article>\n"
        ));
    }

    if current_date.is_some() {
        html.push_str("</section>");
    } else {
        html.push_str("<p>История пока пуста.</p>");
    }

    html.push_str("</body></html>");
    Ok(html)
}
