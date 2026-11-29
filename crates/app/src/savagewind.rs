use std::path::{Path, PathBuf};

use model::totk::{WorldLayer, WorldPlayer};

use crate::live::Mem;

pub const SAVAGEWIND_EXE: &str = "savagewind.exe";

pub const PLAYER_INFO_SITE: u64 = 0x0070_01e1_3ed0;
pub const POSITION_OFFSET: u64 = 0x88;

pub fn read_live_player<M: Mem + ?Sized>(mem: &M) -> Option<WorldPlayer> {
    let pointer = mem.read(PLAYER_INFO_SITE, 8)?;
    let info = u64::from_le_bytes(pointer.get(..8)?.try_into().ok()?);
    if info == 0 {
        return None;
    }
    let pos = mem.read(info + POSITION_OFFSET, 12)?;
    let x = f32::from_le_bytes(pos.get(0..4)?.try_into().ok()?) as f64;
    let z = f32::from_le_bytes(pos.get(8..12)?.try_into().ok()?) as f64;
    if !x.is_finite()
        || !z.is_finite()
        || x.abs() > 6000.0
        || z.abs() > 5000.0
        || (x == 0.0 && z == 0.0)
    {
        return None;
    }
    Some(WorldPlayer {
        at: [x, z],
        layer: WorldLayer::Surface,
    })
}

pub fn savagewind_save_folder(data_root: &Path) -> PathBuf {
    let profile = std::fs::read_to_string(data_root.join("save_profile.txt"))
        .map(|text| text.trim().to_string())
        .unwrap_or_default();
    let named = !profile.is_empty()
        && profile != "Default"
        && !profile.contains(['/', '\\'])
        && profile != "."
        && profile != "..";
    let save = if named {
        data_root.join("save-profiles").join(&profile).join("save")
    } else {
        data_root.join("save")
    };
    save.join("save_0")
}

pub fn savagewind_data_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = std::env::var_os("SAVAGEWIND_DATA_ROOT")
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        .into_iter()
        .collect();
    if cfg!(target_os = "linux") {
        let xdg = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|dir| dir.is_absolute())
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(|home| PathBuf::from(home).join(".local").join("share"))
            });
        if let Some(dir) = xdg {
            roots.push(dir.join("savagewind"));
        }
    }
    roots
}
