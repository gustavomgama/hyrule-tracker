use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use app::live::mem::csv_pids;
use app::live::player::{PlayerReader, PlayerStage, MAIN_MOD0_OFFSET};
use app::live::source::{spawn, LiveEvent, LiveOptions};
use app::live::tables::{
    area_from, build_live, fingerprint, locate, location_strings, matches_reference, read_tables,
    readable_ranges, sweep_ranges, ValueKind, GUEST_BASE, LAYOUTS, LOCATION_KEY,
};
use app::live::{GameProcess, Mem, Region};
use gamedata::parser::{parse_game_data, GameDataFile, Value};
use model::state::LiveStatus;

const HINT: u64 = 0x1010_99f4_f418;
const WINDOW: u64 = 0x8_0000;
const VTABLE: u64 = 0x54_3210;
const LOC_VTABLE: u64 = 0x77_1234;
const LOC_PTR: u64 = 0x2000_0000;
const BIG_KEY: u64 = 0x1000_0000_0000_0001;
const BOOL_AT: usize = 0x1_0000;
const INT_AT: usize = 0x3_0000;
const ENUM_AT: usize = 0x5_0000;
const STRING_AT: usize = 0x7_0000;
const INT64_AT: usize = 0x9_0000;
const B64_AT: usize = 0xB_0000;
const LOC_AT: usize = 0xD_0000;
const BOOL_COUNT: usize = 2100;
const INT_COUNT: usize = 250;
const ENUM_COUNT: usize = 40;
const STRING_COUNT: usize = 6;
const INT64_COUNT: usize = 12;
const B64_COUNT: usize = 1200;
const CODE_AT: u64 = 0x0800_0000;
const MOD0: [u8; 16] = [
    0x4d, 0x4f, 0x44, 0x30, 0x54, 0x67, 0x03, 0x01, 0x24, 0xfb, 0x0f, 0x01, 0x6c, 0x34, 0x25, 0x01,
];

struct Fake {
    spans: Vec<(u64, Vec<u8>)>,
    regions: Vec<Region>,
}

impl Fake {
    fn new() -> Self {
        Fake {
            spans: Vec::new(),
            regions: Vec::new(),
        }
    }

    fn span(&mut self, addr: u64, len: usize) -> &mut [u8] {
        self.spans.push((addr, vec![0u8; len]));
        let (_, data) = self.spans.last_mut().expect("span");
        data
    }
}

impl Mem for Fake {
    fn read(&self, addr: u64, len: usize) -> Option<Vec<u8>> {
        let (base, data) = self
            .spans
            .iter()
            .find(|(b, d)| addr >= *b && addr - *b + len as u64 <= d.len() as u64)?;
        let at = (addr - *base) as usize;
        Some(data[at..at + len].to_vec())
    }
}

impl GameProcess for Fake {
    fn pid(&self) -> u32 {
        4242
    }

    fn regions(&self) -> Vec<Region> {
        self.regions.clone()
    }

    fn alive(&self) -> bool {
        true
    }
}

fn put_u32(buf: &mut [u8], at: usize, v: u32) {
    buf[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

fn put_u64(buf: &mut [u8], at: usize, v: u64) {
    buf[at..at + 8].copy_from_slice(&v.to_le_bytes());
}

fn put_i32(buf: &mut [u8], at: usize, v: i32) {
    buf[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

fn put_i64(buf: &mut [u8], at: usize, v: i64) {
    buf[at..at + 8].copy_from_slice(&v.to_le_bytes());
}

fn put_f32(buf: &mut [u8], at: usize, v: f32) {
    buf[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

fn put_text(buf: &mut [u8], at: usize, text: &str) {
    buf[at..at + text.len()].copy_from_slice(text.as_bytes());
}

fn layout(kind: ValueKind) -> (usize, usize) {
    let l = LAYOUTS
        .iter()
        .find(|l| l.kind == kind)
        .expect("every value kind has a layout");
    (l.stride, l.value_offset)
}

fn records(buf: &mut [u8], at: usize, kind: ValueKind, count: usize) {
    let (stride, _) = layout(kind);
    for i in 0..count {
        put_u64(buf, at + i * stride, VTABLE);
    }
}

fn index(buf: &mut [u8], at: usize, pairs: &[(u32, u32)]) {
    for (n, (hash, slot)) in pairs.iter().enumerate() {
        put_u32(buf, at - 0x20 + n * 8, *hash);
        put_u32(buf, at - 0x20 + n * 8 + 4, *slot);
    }
}

fn reference() -> GameDataFile {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/gamedata/types.bin");
    let bytes = std::fs::read(path).expect("types.bin");
    parse_game_data(&bytes).expect("types.bin parses")
}

fn heap() -> Fake {
    let mut mem = Fake::new();
    {
        let buf = mem.span(HINT - WINDOW, (WINDOW * 2) as usize);

        records(buf, BOOL_AT, ValueKind::Bool, BOOL_COUNT);
        let (stride, value) = layout(ValueKind::Bool);
        buf[BOOL_AT + 5 * stride + value] = 1;
        index(buf, BOOL_AT, &[(1, 5), (2, 7)]);

        records(buf, INT_AT, ValueKind::Int, INT_COUNT);
        let (stride, value) = layout(ValueKind::Int);
        put_i32(buf, INT_AT + 3 * stride + value, -2);
        index(buf, INT_AT, &[(4, 3)]);

        records(buf, ENUM_AT, ValueKind::Enum, ENUM_COUNT);
        let (stride, value) = layout(ValueKind::Enum);
        put_u32(buf, ENUM_AT + 2 * stride + value, 3_045_861_827);
        index(buf, ENUM_AT, &[(8, 2)]);

        records(buf, STRING_AT, ValueKind::String64, STRING_COUNT);
        let (stride, value) = layout(ValueKind::String64);
        put_text(buf, STRING_AT + stride + value, "Template of Time");
        index(buf, STRING_AT, &[(0x12, 1)]);

        records(buf, INT64_AT, ValueKind::Int64, INT64_COUNT);
        let (stride, value) = layout(ValueKind::Int64);
        put_i64(buf, INT64_AT + 4 * stride + value, -9_007_199_254_740_993);
        index(buf, INT64_AT, &[(0x18, 4)]);

        for j in 0..B64_COUNT {
            let key = if j + 1 < B64_COUNT {
                (j + 1) as u64
            } else {
                BIG_KEY
            };
            put_u64(buf, B64_AT + j * 16, key);
            if key == 1 || key == BIG_KEY {
                buf[B64_AT + j * 16 + 12] = 1;
            }
        }

        put_u64(buf, LOC_AT, LOC_VTABLE);
        put_u64(buf, LOC_AT + 0x90, LOC_VTABLE);
        put_u64(buf, LOC_AT + 0x120, LOC_VTABLE);
        put_u32(buf, LOC_AT + 0x90 + 0x80, 2);
        put_u64(buf, LOC_AT + 0x90 + 0x88, LOC_PTR);
        index(buf, LOC_AT, &[(LOCATION_KEY, 1)]);
    }
    {
        let guest = mem.span(GUEST_BASE + LOC_PTR, 2 * 0x50);
        put_u64(guest, 0, LOC_PTR + 0x0c);
        put_text(guest, 0x0c, "Hyrule Field");
        put_u64(guest, 0x50, LOC_PTR + 0x50 + 0x0c);
        put_text(guest, 0x50 + 0x0c, "Death Mountain");
    }
    mem
}

fn live_tables(mem: &Fake, reference: &GameDataFile) -> app::live::tables::LiveTables {
    locate(mem, reference, HINT, WINDOW, false).expect("the progress tables are found")
}

#[test]
fn the_tables_are_located_from_the_hint() {
    let mem = heap();
    let reference = reference();
    let tables = live_tables(&mem, &reference);

    let kinds: Vec<ValueKind> = tables.records.iter().map(|t| t.kind).collect();
    assert_eq!(
        kinds,
        [
            ValueKind::Bool,
            ValueKind::Int,
            ValueKind::Enum,
            ValueKind::String64,
            ValueKind::Int64,
        ]
    );
    let counts: Vec<usize> = tables.records.iter().map(|t| t.count).collect();
    assert_eq!(
        counts,
        [BOOL_COUNT, INT_COUNT, ENUM_COUNT, STRING_COUNT, INT64_COUNT]
    );
    assert!(tables.records.iter().all(|t| t.vtable == VTABLE));
    assert_eq!(tables.records[0].index.get(&1), Some(&5));
    assert_eq!(tables.records[0].index.get(&2), Some(&7));
    assert_eq!(tables.records[3].index.get(&0x12), Some(&1));
    assert_eq!(tables.b64.count, B64_COUNT);
    assert!(!tables.b64.unclassified);
    let location = tables.location.expect("a location table");
    assert_eq!(location.base, GUEST_BASE);
    assert!(location.checked);

    let raw = read_tables(&mem, &tables).expect("the tables are readable");
    assert_eq!(raw.len(), 7);
    assert_eq!(raw[0].len(), BOOL_COUNT * 0x18);
    assert_eq!(raw[5].len(), B64_COUNT * 16);
    assert_eq!(raw[6].len(), 2 * 0x50);
}

#[test]
fn the_live_values_match_the_reference_save() {
    let mem = heap();
    let reference = reference();
    let tables = live_tables(&mem, &reference);
    let raw = read_tables(&mem, &tables).expect("the tables are readable");
    let live = build_live(&tables, &raw, &reference, None);

    assert_eq!(live.data.entry(1).expect("bool 1").value, Value::Bool(true));
    assert_eq!(
        live.data.entry(2).expect("bool 2").value,
        Value::Bool(false)
    );
    assert_eq!(live.data.entry(4).expect("int 4").value, Value::Int(-2));
    assert_eq!(
        live.data.entry(8).expect("enum 8").value,
        Value::UInt(3_045_861_827)
    );
    assert_eq!(
        live.data.entry(0x12).expect("string 0x12").value,
        Value::Text("Template of Time".to_string())
    );
    assert_eq!(
        live.data.entry(0x18).expect("int64 0x18").value,
        Value::Int64(-9_007_199_254_740_993)
    );
    assert_eq!(live.data.bool64, BTreeSet::from([1, BIG_KEY]));
    assert_eq!(
        live.data.entry(LOCATION_KEY).expect("location").value,
        Value::List(vec![
            Value::Text("Hyrule Field".to_string()),
            Value::Text("Death Mountain".to_string()),
        ])
    );
    assert!(live.missing.is_empty());
    assert!(live.missing_flags.is_empty());
    assert!(live.resettable.is_empty());
    assert!(live.resettable_known);
    assert!(matches_reference(&live.agreement));
}

#[test]
fn a_flag_that_reads_false_breaks_the_match() {
    let mem = heap();
    let reference = reference();
    let tables = live_tables(&mem, &reference);
    let mut raw = read_tables(&mem, &tables).expect("the tables are readable");
    let (stride, value) = layout(ValueKind::Bool);
    raw[0][5 * stride + value] = 0;

    let loose = build_live(&tables, &raw, &reference, None);
    assert!(loose.missing_flags.is_empty());
    assert!(!matches_reference(&loose.agreement));

    let permanent = BTreeSet::from([1]);
    let strict = build_live(&tables, &raw, &reference, Some(&permanent));
    assert_eq!(strict.missing_flags, vec![1]);
    assert!(!matches_reference(&strict.agreement));
}

#[test]
fn the_fingerprint_follows_bool_bits_and_watched_ints() {
    let mem = heap();
    let reference = reference();
    let tables = live_tables(&mem, &reference);
    let raw = read_tables(&mem, &tables).expect("the tables are readable");
    let none = BTreeSet::new();

    let base = fingerprint(&tables, &raw, &none);
    assert_eq!(base, fingerprint(&tables, &raw, &none));

    let (stride, value) = layout(ValueKind::Int);
    let mut int_changed = raw.clone();
    int_changed[1][3 * stride + value] = 7;
    assert_eq!(base, fingerprint(&tables, &int_changed, &none));
    let watched = BTreeSet::from([4]);
    assert_ne!(base, fingerprint(&tables, &int_changed, &watched));

    let (stride, value) = layout(ValueKind::Bool);
    let mut bool_changed = raw.clone();
    bool_changed[0][5 * stride + value] = 0;
    assert_ne!(base, fingerprint(&tables, &bool_changed, &none));
}

#[test]
fn location_strings_read_each_element() {
    let mem = heap();
    let reference = reference();
    let tables = live_tables(&mem, &reference);
    let raw = read_tables(&mem, &tables).expect("the tables are readable");
    assert_eq!(
        location_strings(&raw[6]),
        ["Hyrule Field".to_string(), "Death Mountain".to_string()]
    );
}

#[test]
fn the_area_uses_the_last_real_element() {
    let list = Value::List(vec![
        Value::Text("Ignored".to_string()),
        Value::Text("\\0Placeholder".to_string()),
        Value::Text("Faron Woods".to_string()),
        Value::Text(String::new()),
    ]);
    assert_eq!(area_from("Faron", Some(&list)), "Faron/Faron Woods");
    assert_eq!(area_from("Faron", None), "Faron");
    let only_skip = Value::List(vec![Value::Text("\\0x".to_string())]);
    assert_eq!(area_from("Faron", Some(&only_skip)), "Faron");
}

#[test]
fn csv_pids_reads_tasklist_rows() {
    let text = "\"hyrule-warriors.exe\",\"1234\",\"Console\",\"1\",\"100 K\"\r\n\
                \"hyrule-warriors.exe\",\"5678\",\"Console\",\"1\",\"100 K\"\r\n";
    assert_eq!(csv_pids(text), vec![1234, 5678]);
    assert!(csv_pids("INFO: No tasks are running").is_empty());
}

#[test]
fn memory_ranges_merge_contiguous_chunks() {
    let regions = vec![
        Region {
            base: 0x1000_0000,
            size: 8 << 20,
            kind: 0x40000,
        },
        Region {
            base: 0x1080_0000,
            size: 8 << 20,
            kind: 0x40000,
        },
        Region {
            base: 0x2000_0000,
            size: 1 << 20,
            kind: 0x40000,
        },
        Region {
            base: 0x3000_0000,
            size: 8 << 20,
            kind: 0x20000,
        },
    ];
    assert_eq!(sweep_ranges(&regions), vec![(0x1000_0000, 0x1100_0000)]);
    assert_eq!(
        readable_ranges(&regions),
        vec![(0x1000_0000, 0x1100_0000), (0x3000_0000, 0x3080_0000)]
    );
}

#[test]
fn the_player_reader_finds_the_link_struct() {
    let main_base = CODE_AT - MAIN_MOD0_OFFSET;
    let mut mem = Fake::new();
    mem.regions = vec![Region {
        base: CODE_AT,
        size: 0x1_0000,
        kind: 0x40000,
    }];
    {
        let code = mem.span(CODE_AT, 0x1_0000);
        code[..MOD0.len()].copy_from_slice(&MOD0);
    }
    {
        let header = mem.span(main_base, 8);
        put_u32(header, 0, 1);
        put_u32(header, 4, MAIN_MOD0_OFFSET as u32);
    }
    {
        let singleton = mem.span(main_base + 0x04e6_c7a8, 0x18);
        put_u64(singleton, 0, 0x20_0000_0000);
    }
    {
        let object = mem.span(0x20_0000_0000, 0x18);
        put_u64(object, 0x10, 0x21_0000_0000);
    }
    {
        let head = mem.span(0x21_0000_0000, 0x60);
        put_u64(head, 0, main_base + 0x04ba_27c8);
        put_u32(head, 0x50, 40);
        put_u64(head, 0x58, 0x22_0000_0000);
    }
    {
        let arr = mem.span(0x22_0000_0000, 0x130);
        put_u64(arr, 0x38, 0x24_0000_0000);
        put_u64(arr, 0x120, 0x23_0000_0000);
    }
    {
        let sub36 = mem.span(0x23_0000_0000, 0x40);
        put_u64(sub36, 0, main_base + 0x04ba_1818);
        put_u64(sub36, 8, main_base + 0x03ee_4f8c);
        put_u64(sub36, 0x10, 0x21_0000_0000);
        put_f32(sub36, 0x1c, 100.0);
        put_f32(sub36, 0x20, 2.5);
        put_f32(sub36, 0x24, -300.0);
        put_f32(sub36, 0x28, 1.0);
        put_f32(sub36, 0x30, 0.0);
    }
    {
        let scene = mem.span(0x24_0000_0000, 0xB4);
        let text = "Work/Banc/Scene/ZoraFountain_Child/ZoraFountain_Child.bcett";
        put_text(scene, 0x34, text);
    }

    let mut reader = PlayerReader::new(0);
    let found = reader.read(&mem, 0);
    assert!(
        found.is_some(),
        "no player: stage {:?}, scan {}",
        reader.stage(),
        reader.scan_info()
    );
    let player = found.expect("the link struct is found");
    assert_eq!(player.pos.x, 100.0);
    assert_eq!(player.pos.y, 2.5);
    assert_eq!(player.pos.z, -300.0);
    assert_eq!(player.pos.yaw, 90.0);
    assert_eq!(player.scene.as_deref(), Some("ZoraFountain_Child"));
    assert!(reader.module_found());
    assert_eq!(reader.stage(), PlayerStage::Ok);
    assert_eq!(reader.base(), 0);
}

#[test]
fn the_live_thread_reports_status_and_stops() {
    let (handle, events) = spawn(LiveOptions::default());
    let deadline = Instant::now() + Duration::from_secs(5);
    let first = events
        .recv_timeout(Duration::from_secs(5))
        .expect("the first event arrives");
    match first {
        LiveEvent::Status(info) => assert_eq!(info.status, LiveStatus::NoGame),
        other => panic!("expected a status event, got {other:?}"),
    }
    handle.stop();
    let mut stopped = false;
    while Instant::now() < deadline {
        match events.recv_timeout(Duration::from_millis(200)) {
            Ok(LiveEvent::Status(info)) if info.status == LiveStatus::Off => {
                stopped = true;
                break;
            }
            Ok(_) => continue,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    assert!(stopped, "the reader reports Off after stop");
}
