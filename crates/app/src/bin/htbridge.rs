use std::env;
use std::io::{self, BufReader};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use app::bridge::{serve, Backend};
use app::settings::SettingsStore;
use app::{Controller, Dataset};
use htcore::Tracker;

const USAGE: &str =
    "usage: htbridge --settings <settings.json> [--data <app dir>] [--version <text>]";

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
    let tracker = Tracker::new(dataset.checklist, dataset.mapping, &[]);
    let mut backend = Backend::new(
        Controller::new(settings, tracker),
        Some(dataset.logic),
        &version,
        &log_dir.to_string_lossy(),
    );
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    serve(&mut backend, BufReader::new(stdin.lock()), &mut out).map_err(|error| error.to_string())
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
