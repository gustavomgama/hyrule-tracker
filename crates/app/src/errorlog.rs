use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::Path;

use crate::clock;

pub fn log_error(user_data: &Path, context: &str, detail: &str) -> io::Result<()> {
    let line = format!(
        "[{}] {}: {}\n",
        clock::iso8601(clock::now_ms()),
        context,
        detail
    );
    eprint!("{line}");
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(user_data.join("error.log"))?
        .write_all(line.as_bytes())
}
