pub fn murmur3(bytes: &[u8], seed: u32) -> u32 {
    const C1: u32 = 0xcc9e_2d51;
    const C2: u32 = 0x1b87_3593;
    let mut h = seed;
    let n = bytes.len() & !3;
    let mut i = 0;
    while i < n {
        let mut k = u32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
        k = k.wrapping_mul(C1).rotate_left(15).wrapping_mul(C2);
        h ^= k;
        h = h.rotate_left(13).wrapping_mul(5).wrapping_add(0xe654_6b64);
        i += 4;
    }
    let rest = bytes.len() & 3;
    let mut k = 0u32;
    if rest == 3 {
        k ^= u32::from(bytes[n + 2]) << 16;
    }
    if rest >= 2 {
        k ^= u32::from(bytes[n + 1]) << 8;
    }
    if rest >= 1 {
        k ^= u32::from(bytes[n]);
        h ^= k.wrapping_mul(C1).rotate_left(15).wrapping_mul(C2);
    }
    h ^= bytes.len() as u32;
    h ^= h >> 16;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2_ae35);
    h ^= h >> 16;
    h
}

pub fn murmur3_str(input: &str) -> u32 {
    murmur3(input.as_bytes(), 0)
}

pub fn hex32(n: u32) -> String {
    format!("0x{n:08X}")
}

pub fn hex64(n: u64) -> String {
    format!("0x{n:016X}")
}
