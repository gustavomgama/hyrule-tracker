use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const FETCHED: [&str; 2] = ["items", "reference"];

pub fn run(root: &Path, output: &Path) -> Result<(), String> {
    node(root, &["scripts/ensure-atlas-images.mjs"])?;
    node(root, &["node_modules/vite/bin/vite.js", "build"])?;
    for folder in FETCHED {
        let source = root.join("assets/images").join(folder);
        if source.is_dir() {
            copy(&source, &output.join("images").join(folder))?;
        }
    }
    let absent = missing(output);
    if !absent.is_empty() {
        return Err(format!(
            "{} is missing after the build",
            absent
                .iter()
                .map(|rel| output.join(rel).display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    let index = output.join("index.html");
    let size = fs::metadata(&index).map_err(|err| format!("{}: {err}", index.display()))?;
    println!("web {} {} bytes", index.display(), size.len());
    Ok(())
}

fn missing(output: &Path) -> Vec<PathBuf> {
    let mut absent = Vec::new();
    if !output.join("index.html").is_file() {
        absent.push(PathBuf::from("index.html"));
    }
    let atlas = Path::new("images").join("atlas");
    if !output.join(&atlas).is_dir() {
        absent.push(atlas);
    }
    absent
}

fn copy(source: &Path, target: &Path) -> Result<(), String> {
    fs::create_dir_all(target).map_err(|err| format!("{}: {err}", target.display()))?;
    let entries = fs::read_dir(source).map_err(|err| format!("{}: {err}", source.display()))?;
    for entry in entries {
        let entry = entry.map_err(|err| format!("{}: {err}", source.display()))?;
        let path = entry.path();
        let dest = target.join(entry.file_name());
        if path.is_dir() {
            copy(&path, &dest)?;
        } else {
            fs::copy(&path, &dest).map_err(|err| format!("{}: {err}", dest.display()))?;
        }
    }
    Ok(())
}

fn node(root: &Path, args: &[&str]) -> Result<(), String> {
    let status = Command::new("node")
        .args(args)
        .current_dir(root)
        .status()
        .map_err(|err| format!("node not found: {err}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "node {} exited {}",
            args.join(" "),
            status.code().unwrap_or_default()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("ht-web-{name}"));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn a_bundle_without_the_page_or_the_atlas_is_named() {
        let empty = scratch("empty");
        assert_eq!(missing(&empty).len(), 2);
        fs::write(empty.join("index.html"), "<html></html>").unwrap();
        fs::create_dir_all(empty.join("images").join("atlas")).unwrap();
        assert!(missing(&empty).is_empty());
        fs::remove_dir_all(&empty).unwrap();
    }

    #[test]
    fn a_fetched_folder_is_copied_with_its_files() {
        let source = scratch("copy-source");
        let target = scratch("copy-target");
        fs::create_dir_all(source.join("nested")).unwrap();
        fs::write(source.join("a.webp"), "a").unwrap();
        fs::write(source.join("nested/b.webp"), "b").unwrap();
        copy(&source, &target).unwrap();
        assert!(target.join("a.webp").is_file());
        assert!(target.join("nested/b.webp").is_file());
        fs::remove_dir_all(&source).unwrap();
        fs::remove_dir_all(&target).unwrap();
    }
}
