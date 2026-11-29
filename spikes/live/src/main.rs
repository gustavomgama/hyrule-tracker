#![windows_subsystem = "console"]

use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows_sys::Win32::System::Memory::{MEMORY_BASIC_INFORMATION, VirtualQueryEx};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
};

const GUEST_BASE: u64 = 0x1000_0000_0000;
const MAIN_MOD0_OFFSET: u64 = 0x03c4_705c;
const MAIN_MOD0_PATTERN: [u8; 16] = [
    0x4d, 0x4f, 0x44, 0x30, 0x54, 0x67, 0x03, 0x01, 0x24, 0xfb, 0x0f, 0x01, 0x6c, 0x34, 0x25, 0x01,
];
const OWL_MOD0_PATTERN: [u8; 12] = [
    0x4f, 0x77, 0x6c, 0x2e, 0x6e, 0x73, 0x73, 0x00, 0x4d, 0x4f, 0x44, 0x30,
];
const SINGLETON_BSS: [u64; 2] = [0x04e6_c7a8, 0x04e6_c938];
const SUB36_VT1: u64 = 0x04ba_1818;
const SUB36_VT2: u64 = 0x03ee_4f8c;
const POBJ_VT: u64 = 0x04ba_27c8;
const MIN_HEAP: u64 = 0x10_0000_0000;
const CODE_LO: u64 = 0x0800_0000;
const CODE_HI: u64 = 0x2_0000_0000;
const CODE_NEAR: u64 = 0x8000_0000;
const CHUNK: u64 = 1 << 20;
const SCENE_PREFIX: &[u8] = b"Work/Banc/Scene/";
const MEM_COMMIT: u32 = 0x1000;
const PAGE_NOACCESS: u32 = 0x01;
const PAGE_GUARD: u32 = 0x100;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

struct Proc {
    handle: HANDLE,
}

impl Proc {
    fn open(pid: u32) -> Option<Self> {
        let handle =
            unsafe { OpenProcess(PROCESS_VM_READ | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if handle.is_null() {
            None
        } else {
            Some(Self { handle })
        }
    }

    fn read(&self, addr: u64, len: usize) -> Option<Vec<u8>> {
        let mut buf = vec![0u8; len];
        let ok = unsafe {
            ReadProcessMemory(
                self.handle,
                addr as *const c_void,
                buf.as_mut_ptr() as *mut c_void,
                len,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 { None } else { Some(buf) }
    }

    fn regions(&self) -> Vec<(u64, u64)> {
        let mut out = Vec::new();
        let mut addr = 0u64;
        loop {
            let mut mbi: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
            let got = unsafe {
                VirtualQueryEx(
                    self.handle,
                    addr as *const c_void,
                    &mut mbi,
                    std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
                )
            };
            if got == 0 {
                break;
            }
            let base = mbi.BaseAddress as u64;
            let size = mbi.RegionSize as u64;
            let protect = mbi.Protect;
            if mbi.State == MEM_COMMIT
                && protect != 0
                && protect & PAGE_NOACCESS == 0
                && protect & PAGE_GUARD == 0
            {
                out.push((base, size));
            }
            if base + size <= addr {
                break;
            }
            addr = base + size;
        }
        out
    }
}

impl Drop for Proc {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.handle) };
    }
}

struct Player {
    x: f64,
    y: f64,
    z: f64,
    yaw: f64,
}

fn u32le(buf: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(buf[at..at + 4].try_into().unwrap())
}

fn u64le(buf: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(buf[at..at + 8].try_into().unwrap())
}

fn f32le(buf: &[u8], at: usize) -> f64 {
    f32::from_le_bytes(buf[at..at + 4].try_into().unwrap()) as f64
}

fn fixed(v: f64, digits: usize) -> f64 {
    format!("{:.*}", digits, v).parse().unwrap()
}

struct Reader<'a> {
    mem: &'a Proc,
}

impl<'a> Reader<'a> {
    fn guest(&self, addr: u64, len: usize) -> Option<Vec<u8>> {
        self.mem.read(GUEST_BASE + addr, len)
    }

    fn u64_at(&self, addr: u64) -> u64 {
        self.guest(addr, 8).map(|b| u64le(&b, 0)).unwrap_or(0)
    }

    fn is_main_header(&self, addr: u64) -> bool {
        match self.guest(addr, 8) {
            Some(b) => u32le(&b, 0) == 1 && u32le(&b, 4) as u64 == MAIN_MOD0_OFFSET,
            None => false,
        }
    }

    fn find_main_base(&self) -> Option<u64> {
        let lo = GUEST_BASE + CODE_LO;
        let hi = GUEST_BASE + CODE_HI;
        let near = GUEST_BASE + CODE_NEAR;
        let mut blocks: Vec<(u64, u64)> = Vec::new();
        for (base, size) in self.mem.regions() {
            let start = base.max(lo);
            let end = (base + size).min(hi);
            if end <= start {
                continue;
            }
            if start < near && near < end {
                blocks.push((near, end));
                blocks.push((start, near));
            } else {
                blocks.push((start, end));
            }
        }
        blocks.sort_by_key(|b| distance(b, near));
        let total: u64 = blocks.iter().map(|b| b.1 - b.0).sum();
        println!("scan {} blocks, {} MiB in the code window", blocks.len(), total >> 20);
        for (start, end) in blocks {
            let mut at = start;
            while at < end {
                let len = (end - at).min(CHUNK + 16) as usize;
                let here = at;
                at += CHUNK;
                let Some(buf) = self.mem.read(here, len) else {
                    continue;
                };
                for (pattern, adjust) in [(MAIN_MOD0_PATTERN.as_slice(), 0i128), (OWL_MOD0_PATTERN.as_slice(), 8)] {
                    for i in 0..=buf.len().saturating_sub(pattern.len()) {
                        if &buf[i..i + pattern.len()] != pattern {
                            continue;
                        }
                        let base = here as i128 + i as i128 + adjust
                            - (GUEST_BASE + MAIN_MOD0_OFFSET) as i128;
                        if base > 0 && self.is_main_header(base as u64) {
                            return Some(base as u64);
                        }
                    }
                }
            }
        }
        None
    }

    fn resolve_sub36(&self, main_base: u64) -> u64 {
        for off in SINGLETON_BSS {
            let singleton = self.u64_at(main_base + off);
            if singleton <= MIN_HEAP {
                continue;
            }
            let p_obj = self.u64_at(singleton + 0x10);
            if p_obj <= MIN_HEAP {
                continue;
            }
            let Some(head) = self.guest(p_obj, 0x60) else {
                continue;
            };
            if u64le(&head, 0) != main_base + POBJ_VT {
                continue;
            }
            let count = u32le(&head, 0x50);
            let arr = u64le(&head, 0x58);
            if count <= 36 || count > 128 || arr <= MIN_HEAP {
                continue;
            }
            let sub36 = self.u64_at(arr + 36 * 8);
            if sub36 > MIN_HEAP {
                return sub36;
            }
        }
        0
    }

    fn parse_player(&self, sub36: u64, vt1: u64, vt2: u64) -> Option<Player> {
        let buf = self.guest(sub36, 0x40)?;
        if u64le(&buf, 0) != vt1 || u64le(&buf, 8) != vt2 {
            return None;
        }
        let x = f32le(&buf, 0x1c);
        let y = f32le(&buf, 0x20);
        let z = f32le(&buf, 0x24);
        if !valid_coord(x, y, z) {
            return None;
        }
        let dx = f32le(&buf, 0x28);
        let dz = f32le(&buf, 0x30);
        let yaw = if dx.is_finite() && dz.is_finite() && dx.hypot(dz) > 0.01 {
            (dx.atan2(-dz) * 180.0 / std::f64::consts::PI + 360.0) % 360.0
        } else {
            0.0
        };
        Some(Player {
            x: fixed(x, 2),
            y: fixed(y, 2),
            z: fixed(z, 2),
            yaw: fixed(yaw, 1),
        })
    }

    fn read_scene(&self, sub36: u64) -> Option<String> {
        let p_obj = self.u64_at(sub36 + 0x10);
        let mut sub7 = 0u64;
        if p_obj > MIN_HEAP {
            if let Some(head) = self.guest(p_obj, 0x60) {
                let count = u32le(&head, 0x50);
                let arr = u64le(&head, 0x58);
                if count > 7 && count <= 128 && arr > MIN_HEAP {
                    sub7 = self.u64_at(arr + 7 * 8);
                }
            }
        }
        if sub7 > MIN_HEAP {
            if let Some(name) = self.guest(sub7 + 0x34, 0x80).and_then(|b| scene_from(&b)) {
                return Some(name);
            }
        }
        if p_obj > MIN_HEAP {
            if let Some(name) = self.guest(p_obj + 0x768, 0x480).and_then(|b| scene_from(&b)) {
                return Some(name);
            }
        }
        None
    }
}

fn valid_coord(x: f64, y: f64, z: f64) -> bool {
    [x, y, z]
        .iter()
        .all(|v| v.is_finite() && v.abs() < 15000.0)
        && (x.abs() > 0.001 || y.abs() > 0.001 || z.abs() > 0.001)
}

fn distance(block: &(u64, u64), at: u64) -> u128 {
    if at < block.0 {
        (block.0 - at) as u128
    } else if at >= block.1 {
        (at - block.1 + 1) as u128
    } else {
        0
    }
}

fn word(buf: &[u8]) -> (usize, usize) {
    let mut n = 0;
    while n < buf.len() && (buf[n].is_ascii_alphanumeric() || buf[n] == b'_') {
        n += 1;
    }
    (n, n)
}

fn scene_from(buf: &[u8]) -> Option<String> {
    for i in 0..buf.len().saturating_sub(SCENE_PREFIX.len()) {
        if &buf[i..i + SCENE_PREFIX.len()] != SCENE_PREFIX {
            continue;
        }
        let rest = &buf[i + SCENE_PREFIX.len()..];
        let (stage_len, _) = word(rest);
        if stage_len == 0 || rest.get(stage_len) != Some(&b'/') {
            continue;
        }
        let (inner_len, _) = word(&rest[stage_len + 1..]);
        if inner_len == 0 {
            continue;
        }
        let after = &rest[stage_len + 1 + inner_len..];
        if after.starts_with(b".bcett") {
            let name = &rest[stage_len + 1..stage_len + 1 + inner_len];
            return Some(String::from_utf8_lossy(name).into_owned());
        }
    }
    None
}

fn longshot_pids() -> Vec<u32> {
    let out = std::process::Command::new("tasklist.exe")
        .args(["/FI", "IMAGENAME eq Longshot.exe", "/FO", "CSV", "/NH"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    let Ok(out) = out else { return Vec::new() };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| {
            let mut parts = line.split("\",\"");
            parts.next()?;
            let pid = parts.next()?.trim_end_matches('"');
            pid.parse().ok()
        })
        .collect()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut pids: Vec<u32> = Vec::new();
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--pid" {
            i += 1;
            if let Some(pid) = args.get(i).and_then(|p| p.parse().ok()) {
                pids.push(pid);
            }
        }
        i += 1;
    }
    if pids.is_empty() {
        pids = longshot_pids();
    }
    if pids.is_empty() {
        println!("stage no-game");
        std::process::exit(1);
    }
    for pid in pids {
        let Some(proc) = Proc::open(pid) else {
            println!("pid {pid}");
            println!("stage no-process");
            continue;
        };
        let reader = Reader { mem: &proc };
        let Some(main_base) = reader.find_main_base() else {
            println!("pid {pid}");
            println!("stage no-module");
            continue;
        };
        let sub36 = reader.resolve_sub36(main_base);
        let player = if sub36 == 0 {
            None
        } else {
            reader.parse_player(sub36, main_base + SUB36_VT1, main_base + SUB36_VT2)
        };
        let Some(player) = player else {
            println!("pid {pid}");
            println!("stage no-player");
            continue;
        };
        println!("pid {pid}");
        println!("stage ok");
        println!(
            "pos {:.2} {:.2} {:.2} {:.1}",
            player.x + 0.0,
            player.y + 0.0,
            player.z + 0.0,
            player.yaw + 0.0
        );
        println!("scene {}", reader.read_scene(sub36).unwrap_or_else(|| "-".to_string()));
        return;
    }
    std::process::exit(1);
}
