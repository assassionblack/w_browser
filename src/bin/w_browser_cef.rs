#![allow(unexpected_cfgs)]

#[path = "../cef_app.rs"]
mod cef_app;

#[path = "../config.rs"]
mod config;

use cef::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Для Linux это пустой marker; на macOS он удерживает загруженную библиотеку.
    let _ = cef::api_hash(cef::sys::CEF_API_VERSION_LAST, 0);

    let args = cef::args::Args::new();
    let cmd_line = args
        .as_cmd_line()
        .ok_or_else(|| std::io::Error::other("Не удалось разобрать аргументы CEF"))?;

    let type_switch = CefString::from("type");
    let is_browser_process = cmd_line.has_switch(Some(&type_switch)) != 1;
    let main_args = args.as_main_args();

    let (config, _config_document) = config::ConfigDocument::load()?;
    let mut app = cef_app::new_app(config.browser.homepage);

    // Вызывается и для основного процесса, и для CEF-подпроцессов.
    let process_code = execute_process(
        Some(&main_args),
        Some(&mut app),
        std::ptr::null_mut(),
    );

    if process_code >= 0 {
        std::process::exit(process_code);
    }
    if process_code != -1 {
        return Err(std::io::Error::other(
            "Не удалось запустить CEF-подпроцесс",
        )
        .into());
    }

    if !is_browser_process {
        if process_code < 0 {
            return Err(std::io::Error::other("Не удалось запустить CEF-подпроцесс").into());
        }
        return Ok(());
    }

    if process_code != -1 {
        return Err(std::io::Error::other("Ошибка запуска основного процесса CEF").into());
    }

    let (config, _config_document) =
    config::ConfigDocument::load().map_err(std::io::Error::other)?;

    let mut app = cef_app::new_app(config.browser.homepage);

    let cache_dir = dirs::cache_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("w_browser/cef");
    std::fs::create_dir_all(&cache_dir)?;

    let cache_path = CefString::from(cache_dir.to_string_lossy().as_ref());
    let log_path = CefString::from("/tmp/w_browser_cef.log");

    let settings = Settings {
        root_cache_path: cache_path,
        log_file: log_path,
        log_severity: LogSeverity::VERBOSE,
        ..Default::default()
    };

    if initialize(
        Some(&main_args),
        Some(&settings),
        Some(&mut app),
        std::ptr::null_mut(),
    ) != 1
    {
        return Err(std::io::Error::other("CEF initialize завершился ошибкой").into());
    }

    run_message_loop();
    shutdown();

    Ok(())
}
