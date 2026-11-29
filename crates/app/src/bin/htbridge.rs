use std::env;
use std::io::{self, BufReader};
use std::net::{IpAddr, Ipv4Addr};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use app::bridge::{serve as pipe_serve, Backend};
use app::serve;
use app::settings::SettingsStore;
use app::{clock, Controller, Dataset};
use htcore::Tracker;
use serde_json::{json, Value};

const USAGE: &str = "usage: htbridge --settings <settings.json> [--data <app dir>] [--version <text>] [--serve] [--decky] [--port <n>]";

fn arg(args: &[String], name: &str) -> Option<String> {
    let at = args.iter().position(|value| value == name)?;
    args.get(at + 1).cloned()
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.iter().any(|value| value == "--help" || value == "-h") {
        println!("{USAGE}");
        return Ok(());
    }
    let settings_file = arg(&args, "--settings").ok_or(USAGE)?;
    let app_dir = arg(&args, "--data").map_or_else(|| PathBuf::from("."), PathBuf::from);
    let version = arg(&args, "--version").unwrap_or_else(|| "0.0.0".to_string());
    let settings_file = PathBuf::from(settings_file);
    let log_dir = settings_file
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("logs");
    let dataset = Dataset::load(&app_dir)?;
    let settings = SettingsStore::load(&settings_file);
    let locale = settings.data.locale.clone();
    let port = port_of(&args, &settings);
    let tracker = Tracker::new(dataset.checklist, dataset.mapping, &[]);
    let mut backend = Backend::new(
        Controller::new(settings, tracker),
        Some(dataset.logic),
        &version,
        &log_dir.to_string_lossy(),
    );
    if args.iter().any(|value| value == "--decky") {
        return decky(&app_dir, locale.as_deref(), backend);
    }
    if args.iter().any(|value| value == "--serve") {
        return listen(&app_dir, port, backend);
    }
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    pipe_serve(&mut backend, BufReader::new(stdin.lock()), &mut out)
        .map_err(|error| error.to_string())
}

fn listen(app_dir: &Path, port: u16, backend: Backend) -> Result<(), String> {
    let shared = Arc::new(Mutex::new(backend));
    let root = app_dir.join("dist");
    let mut options = serve::Options::new(root.clone(), serve::tracker_rpc(Arc::clone(&shared)));
    options.port = port;
    options.on_request = Some(Arc::new(|line: &str| println!("{line}")));
    let server = serve::start(options).map_err(|error| error.to_string())?;
    println!("serving {} on port {}", root.display(), server.port());
    pump(shared, server)
}

fn decky(app_dir: &Path, locale: Option<&str>, backend: Backend) -> Result<(), String> {
    let shared = Arc::new(Mutex::new(backend));
    let root = app_dir.join("ui");
    let mut options = serve::Options::new(root, serve::decky_rpc(Arc::clone(&shared)));
    options.port = 0;
    options.host = Some(IpAddr::V4(Ipv4Addr::LOCALHOST));
    let base = format!("/{}/", serve::decky_token()?);
    options.base_path = Some(base.clone());
    options.on_request = Some(Arc::new(|line: &str| {
        println!("{} {line}", clock::iso8601(clock::now_ms()));
    }));
    let server = serve::start(options).map_err(|error| error.to_string())?;
    let query = match locale.and_then(locale_query) {
        Some(locale) => format!("?decky=1&locale={locale}"),
        None => "?decky=1".to_string(),
    };
    let url = format!("http://127.0.0.1:{}{base}{query}", server.port());
    println!("{}", json!({ "url": url }));
    pump(shared, server)
}

fn locale_query(locale: &str) -> Option<&str> {
    let allowed = locale
        .chars()
        .all(|value| value.is_ascii_alphanumeric() || value == '-' || value == '_');
    (allowed && !locale.is_empty()).then_some(locale)
}

fn pump(shared: Arc<Mutex<Backend>>, server: serve::Server) -> Result<(), String> {
    let server = Arc::new(server);
    let watcher = Arc::clone(&server);
    let handle = thread::spawn(move || watch(&shared, &watcher));
    let _ = handle.join();
    Ok(())
}

fn watch(shared: &Mutex<Backend>, server: &serve::Server) {
    let mut last = String::new();
    loop {
        let delay = lock(shared).poll_delay_ms();
        thread::sleep(Duration::from_millis(delay));
        let state = lock(shared).refresh();
        let text = state.to_string();
        if text == last {
            continue;
        }
        last = text;
        server.broadcast("state", &state);
        server.broadcast("player", state.get("player").unwrap_or(&Value::Null));
    }
}

fn lock(shared: &Mutex<Backend>) -> std::sync::MutexGuard<'_, Backend> {
    shared.lock().unwrap_or_else(|error| error.into_inner())
}

fn port_of(args: &[String], settings: &SettingsStore) -> u16 {
    if let Some(text) = arg(args, "--port") {
        return text
            .parse::<u16>()
            .ok()
            .filter(|port| *port == 0 || *port >= 1024)
            .unwrap_or(serve::DEFAULT_PORT);
    }
    let port = settings.data.lan.port;
    if port.fract() == 0.0 && (1024.0..=65535.0).contains(&port) {
        port as u16
    } else {
        serve::DEFAULT_PORT
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("htbridge: {message}");
            ExitCode::FAILURE
        }
    }
}
