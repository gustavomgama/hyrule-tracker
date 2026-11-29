use model::position::PlayerPosition;

use super::find;
use super::mem::GameProcess;

pub const MAIN_MOD0_OFFSET: u64 = 0x03c4_705c;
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
const SCAN_BUDGET: u64 = 768 << 20;
const TICK_BUDGET: u64 = 64 << 20;
const RESCAN_MS: u64 = 10_000;
const SCENE_PREFIX: &[u8] = b"Work/Banc/Scene/";
const SCENE_SUFFIX: &[u8] = b".bcett";

pub fn is_main_header(buf: Option<&[u8]>) -> bool {
    let Some(buf) = buf else {
        return false;
    };
    buf.len() >= 8 && u32_at(buf, 0) == Some(1) && u32_at(buf, 4) == Some(MAIN_MOD0_OFFSET as u32)
}

fn valid_coord(x: f32, y: f32, z: f32) -> bool {
    [x, y, z].iter().all(|v| v.is_finite() && v.abs() < 15000.0)
        && (x.abs() > 0.001 || y.abs() > 0.001 || z.abs() > 0.001)
}

pub fn parse_player_struct(buf: Option<&[u8]>, vt1: u64, vt2: u64) -> Option<PlayerPosition> {
    let buf = buf?;
    if buf.len() < 0x34 {
        return None;
    }
    if u64_at(buf, 0) != Some(vt1) || u64_at(buf, 8) != Some(vt2) {
        return None;
    }
    let x = f32_at(buf, 0x1c)?;
    let y = f32_at(buf, 0x20)?;
    let z = f32_at(buf, 0x24)?;
    if !valid_coord(x, y, z) {
        return None;
    }
    let dx = f32_at(buf, 0x28)?;
    let dz = f32_at(buf, 0x30)?;
    let yaw = if dx.is_finite() && dz.is_finite() && dx.hypot(dz) > 0.01 {
        let deg = (dx as f64).atan2(-(dz as f64)) * 180.0 / std::f64::consts::PI;
        ((deg + 360.0) % 360.0 * 10.0).round() / 10.0
    } else {
        0.0
    };
    Some(PlayerPosition {
        x: round2(x),
        y: round2(y),
        z: round2(z),
        yaw,
    })
}

fn round2(v: f32) -> f64 {
    (v as f64 * 100.0).round() / 100.0
}

pub fn scene_from_buffer(buf: Option<&[u8]>) -> Option<String> {
    let buf = buf?;
    let mut from = 0;
    while let Some(rel) = find(&buf[from..], SCENE_PREFIX) {
        let at = from + rel + SCENE_PREFIX.len();
        if let Some(name) = scene_at(buf, at) {
            return Some(name);
        }
        from = at;
    }
    None
}

fn scene_at(buf: &[u8], at: usize) -> Option<String> {
    let name_end = name_run(buf, at)?;
    let sub_at = name_end + 1;
    let sub_end = name_run(buf, sub_at)?;
    if buf.get(sub_end..sub_end + SCENE_SUFFIX.len())? != SCENE_SUFFIX {
        return None;
    }
    let name = std::str::from_utf8(&buf[at..name_end]).ok()?;
    let sub = std::str::from_utf8(&buf[sub_at..sub_end]).ok()?;
    Some(if sub.is_empty() { name } else { sub }.to_string())
}

fn name_run(buf: &[u8], at: usize) -> Option<usize> {
    let mut end = at;
    while buf
        .get(end)
        .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_')
    {
        end += 1;
    }
    (end > at).then_some(end)
}

#[derive(Clone, Debug, PartialEq)]
pub struct LivePlayer {
    pub pos: PlayerPosition,
    pub scene: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerStage {
    Scanning,
    NoModule,
    NoPlayer,
    Ok,
}

impl PlayerStage {
    pub fn as_str(self) -> &'static str {
        match self {
            PlayerStage::Scanning => "scanning",
            PlayerStage::NoModule => "no-module",
            PlayerStage::NoPlayer => "no-player",
            PlayerStage::Ok => "ok",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Block {
    start: u64,
    end: u64,
}

struct Scan {
    blocks: Vec<Block>,
    i: usize,
    at: u64,
    spent: u64,
    failed: u64,
}

pub struct PlayerReader {
    base: u64,
    fixed_main_base: u64,
    min_heap: u64,
    stage: PlayerStage,
    main_base: u64,
    sub36: u64,
    p_obj: u64,
    sub7: u64,
    scene: Option<String>,
    last_scan: Option<u64>,
    last_yaw: f64,
    scan: Option<Scan>,
    scan_info: String,
}

impl PlayerReader {
    pub fn new(base: u64) -> Self {
        PlayerReader {
            base,
            fixed_main_base: 0,
            min_heap: MIN_HEAP,
            stage: PlayerStage::Scanning,
            main_base: 0,
            sub36: 0,
            p_obj: 0,
            sub7: 0,
            scene: None,
            last_scan: None,
            last_yaw: 0.0,
            scan: None,
            scan_info: String::new(),
        }
    }

    pub fn module_found(&self) -> bool {
        self.main_base != 0
    }

    pub fn with_layout(mut self, main_base: u64, min_heap: u64) -> Self {
        self.fixed_main_base = main_base;
        self.min_heap = min_heap;
        self
    }

    pub fn stage(&self) -> PlayerStage {
        self.stage
    }

    pub fn base(&self) -> u64 {
        self.base
    }

    pub fn scan_info(&self) -> &str {
        &self.scan_info
    }

    pub fn read(&mut self, mem: &dyn GameProcess, now: u64) -> Option<LivePlayer> {
        if self.main_base == 0 && self.fixed_main_base != 0 {
            if !is_main_header(guest(mem, self.base, self.fixed_main_base, 8).as_deref()) {
                self.scan_info = format!("no main module header at 0x{:x}", self.fixed_main_base);
                self.stage = PlayerStage::NoModule;
                return None;
            }
            self.main_base = self.fixed_main_base;
        }
        if self.main_base == 0 {
            self.main_base = self.find_main_base(mem, now);
            if self.main_base == 0 {
                self.stage = if self.scan.is_some() {
                    PlayerStage::Scanning
                } else {
                    PlayerStage::NoModule
                };
                return None;
            }
        }
        let vt1 = self.main_base + SUB36_VT1;
        let vt2 = self.main_base + SUB36_VT2;
        let mut pos = if self.sub36 != 0 {
            parse_player_struct(guest(mem, self.base, self.sub36, 0x40).as_deref(), vt1, vt2)
        } else {
            None
        };
        if pos.is_none() {
            self.sub36 = self.resolve_sub36(mem);
            pos = if self.sub36 != 0 {
                parse_player_struct(guest(mem, self.base, self.sub36, 0x40).as_deref(), vt1, vt2)
            } else {
                None
            };
        }
        let Some(mut pos) = pos else {
            if !is_main_header(guest(mem, self.base, self.main_base, 8).as_deref()) {
                self.main_base = 0;
            }
            self.stage = PlayerStage::NoPlayer;
            return None;
        };
        self.stage = PlayerStage::Ok;
        if pos.yaw == 0.0 {
            pos.yaw = self.last_yaw;
        } else {
            self.last_yaw = pos.yaw;
        }
        let scene = self.read_scene(mem);
        Some(LivePlayer { pos, scene })
    }

    fn read_scene(&mut self, mem: &dyn GameProcess) -> Option<String> {
        let p_obj = if self.sub36 != 0 {
            read_u64(mem, self.base, self.sub36 + 0x10)
        } else {
            0
        };
        if p_obj > self.min_heap && p_obj != self.p_obj {
            self.p_obj = p_obj;
            let head = guest(mem, self.base, p_obj, 0x60);
            let count = head.as_deref().and_then(|h| u32_at(h, 0x50)).unwrap_or(0);
            let arr = head.as_deref().and_then(|h| u64_at(h, 0x58)).unwrap_or(0);
            self.sub7 = if count > 7 && count <= 128 && arr > self.min_heap {
                read_u64(mem, self.base, arr + 7 * 8)
            } else {
                0
            };
        }
        let scene = if self.sub7 > self.min_heap {
            scene_from_buffer(guest(mem, self.base, self.sub7 + 0x34, 0x80).as_deref())
        } else {
            None
        }
        .or_else(|| {
            if self.p_obj > self.min_heap {
                scene_from_buffer(guest(mem, self.base, self.p_obj + 0x768, 0x480).as_deref())
            } else {
                None
            }
        });
        if scene.is_some() {
            self.scene = scene;
        }
        self.scene.clone()
    }

    fn resolve_sub36(&self, mem: &dyn GameProcess) -> u64 {
        for off in SINGLETON_BSS {
            let singleton = read_u64(mem, self.base, self.main_base + off);
            if singleton <= self.min_heap {
                continue;
            }
            let p_obj = read_u64(mem, self.base, singleton + 0x10);
            if p_obj <= self.min_heap {
                continue;
            }
            let Some(head) = guest(mem, self.base, p_obj, 0x60) else {
                continue;
            };
            if u64_at(&head, 0) != Some(self.main_base + POBJ_VT) {
                continue;
            }
            let count = u32_at(&head, 0x50).unwrap_or(0);
            let arr = u64_at(&head, 0x58).unwrap_or(0);
            if count <= 36 || count > 128 || arr <= self.min_heap {
                continue;
            }
            let sub36 = read_u64(mem, self.base, arr + 36 * 8);
            if sub36 > self.min_heap {
                return sub36;
            }
        }
        0
    }

    fn find_main_base(&mut self, mem: &dyn GameProcess, now: u64) -> u64 {
        if self.scan.is_none() {
            if self
                .last_scan
                .is_some_and(|last| now.saturating_sub(last) < RESCAN_MS)
            {
                return 0;
            }
            let lo = self.base + CODE_LO;
            let hi = self.base + CODE_HI;
            let near = self.base + CODE_NEAR;
            let mut blocks: Vec<Block> = Vec::new();
            for r in mem.regions() {
                let start = r.base.max(lo);
                let end = r.base.saturating_add(r.size).min(hi);
                if end <= start {
                    continue;
                }
                if start < near && near < end {
                    blocks.push(Block { start: near, end });
                    blocks.push(Block { start, end: near });
                } else {
                    blocks.push(Block { start, end });
                }
            }
            blocks.sort_by_key(|b| distance(*b, near));
            let total = blocks.iter().map(|b| b.end - b.start).sum();
            let at = blocks.first().map(|b| b.start).unwrap_or(0);
            self.scan_info = format!("{} blocks, {} in the code window", blocks.len(), mib(total));
            self.scan = Some(Scan {
                blocks,
                i: 0,
                at,
                spent: 0,
                failed: 0,
            });
        }
        let base = self.base;
        let mut budget = TICK_BUDGET;
        let mut hit = 0;
        while budget > 0 {
            let Some(scan) = self.scan.as_mut() else {
                break;
            };
            if scan.i >= scan.blocks.len() || scan.spent >= SCAN_BUDGET {
                break;
            }
            let block = scan.blocks[scan.i];
            if scan.at >= block.end {
                scan.i += 1;
                if let Some(next) = scan.blocks.get(scan.i) {
                    scan.at = next.start;
                }
                continue;
            }
            let len = (block.end - scan.at).min(CHUNK + 16);
            let at = scan.at;
            scan.at += CHUNK;
            budget = budget.saturating_sub(len);
            scan.spent += len;
            let Some(buf) = mem.read(at, len as usize) else {
                scan.failed += 1;
                continue;
            };
            if let Some(main_base) = hit_in(mem, &buf, at, base) {
                hit = main_base;
                break;
            }
        }
        if hit != 0 {
            self.scan = None;
            return hit;
        }
        if self
            .scan
            .as_ref()
            .is_some_and(|s| s.i >= s.blocks.len() || s.spent >= SCAN_BUDGET)
        {
            let (spent, failed, tail) = self
                .scan
                .as_ref()
                .map(|s| {
                    (
                        s.spent,
                        s.failed,
                        if s.spent >= SCAN_BUDGET {
                            ", budget used up"
                        } else {
                            ""
                        },
                    )
                })
                .unwrap_or((0, 0, ""));
            self.scan_info = format!(
                "{}; searched {}, {} unreadable chunks{}",
                self.scan_info,
                mib(spent),
                failed,
                tail
            );
            self.scan = None;
            self.last_scan = Some(now);
        }
        0
    }
}

fn hit_in(mem: &dyn GameProcess, buf: &[u8], at: u64, base: u64) -> Option<u64> {
    for (pattern, adjust) in [
        (&MAIN_MOD0_PATTERN[..], 0i128),
        (&OWL_MOD0_PATTERN[..], 8i128),
    ] {
        let mut from = 0;
        while let Some(rel) = find(&buf[from..], pattern) {
            let idx = from + rel;
            let main_base =
                at as i128 + idx as i128 + adjust - base as i128 - MAIN_MOD0_OFFSET as i128;
            if main_base > 0 && main_base <= u64::MAX as i128 {
                let main_base = main_base as u64;
                if is_main_header(guest(mem, base, main_base, 8).as_deref()) {
                    return Some(main_base);
                }
            }
            from = idx + 1;
        }
    }
    None
}

fn distance(b: Block, at: u64) -> u64 {
    if at < b.start {
        b.start - at
    } else if at >= b.end {
        at - b.end + 1
    } else {
        0
    }
}

fn mib(v: u64) -> String {
    format!("{} MiB", v >> 20)
}

fn guest(mem: &dyn GameProcess, base: u64, addr: u64, len: usize) -> Option<Vec<u8>> {
    mem.read(base.wrapping_add(addr), len)
}

fn read_u64(mem: &dyn GameProcess, base: u64, addr: u64) -> u64 {
    guest(mem, base, addr, 8)
        .as_deref()
        .and_then(|b| u64_at(b, 0))
        .unwrap_or(0)
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn u64_at(b: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?))
}

fn f32_at(b: &[u8], at: usize) -> Option<f32> {
    Some(f32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}
