use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use serde::Deserialize;
use sha2::{Digest, Sha256};

const VERSION: &str = env!("SPIKE_VERSION");

#[derive(Deserialize)]
struct Manifest {
    version: String,
    url: String,
    sha256: String,
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut manifest = None;
    let mut report = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--manifest" => {
                manifest = args.get(index + 1).cloned();
                index += 2;
            }
            "--report" => {
                report = args.get(index + 1).map(PathBuf::from);
                index += 2;
            }
            other => fail(&format!("unknown argument {other}")),
        }
    }

    println!("version {VERSION}");

    if manifest.is_none() {
        match report {
            Some(path) => {
                if let Err(e) = fs::write(&path, VERSION) {
                    fail(&format!("report {e}"));
                }
                return;
            }
            None => fail("--manifest is required"),
        }
    }
    let url = manifest.unwrap();
    let body = fetch(&url).unwrap_or_else(|e| fail(&format!("manifest {e}")));
    let text = String::from_utf8(body).unwrap_or_else(|e| fail(&format!("manifest {e}")));
    let next: Manifest = serde_json::from_str(&text).unwrap_or_else(|e| fail(&format!("manifest {e}")));
    println!("latest {}", next.version);
    if next.version == VERSION {
        println!("status up-to-date");
        return;
    }

    let bytes = fetch(&next.url).unwrap_or_else(|e| fail(&format!("download {e}")));
    let digest = hex(&Sha256::digest(&bytes));
    println!("sha256 {digest}");
    if digest != next.sha256 {
        fail(&format!("sha256 mismatch, manifest says {}", next.sha256));
    }
    println!("sha256 match");

    let staged = env::temp_dir().join(format!("update-spike-{}.exe", next.version));
    if let Err(e) = fs::write(&staged, &bytes) {
        fail(&format!("stage {e}"));
    }
    if let Err(e) = self_replace::self_replace(&staged) {
        fail(&format!("replace {e}"));
    }
    let running = env::current_exe().unwrap_or_else(|e| fail(&format!("current exe {e}")));
    println!("replaced {}", running.display());

    let reported = env::temp_dir().join(format!("update-spike-report-{}.txt", next.version));
    let _ = fs::remove_file(&reported);
    let child = Command::new(&running).arg("--report").arg(&reported).status();
    let seen = match child {
        Ok(status) => {
            println!("child {:?}", status.code());
            fs::read_to_string(&reported).unwrap_or_default()
        }
        Err(e) => fail(&format!("relaunch {e}")),
    };
    println!("relaunch version {}", seen.trim());
    if seen.trim() != next.version {
        fail("relaunched binary did not report the new version");
    }
}

fn fetch(url: &str) -> Result<Vec<u8>, String> {
    let response = reqwest::blocking::get(url).map_err(|e| e.to_string())?;
    if !response.status().is_success() {
        return Err(format!("status {}", response.status()));
    }
    response.bytes().map(|b| b.to_vec()).map_err(|e| e.to_string())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn fail(message: &str) -> ! {
    eprintln!("error {message}");
    std::process::exit(1)
}
