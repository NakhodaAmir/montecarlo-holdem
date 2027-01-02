use crate::Card;

const MAX_5_BIT_MASK: usize = 0x1f00;
const MIN_5_BIT_MASK: usize = 0x001f;

const STRAIGHTS: [usize; 10] = [
    0x1f00, // A-K-Q-J-T 
    0x0f80, // K-Q-J-T-9
    0x0fc0, // Q-J-T-9-8
    0x03e0, // J-T-9-8-7
    0x01f0, // T-9-8-7-6
    0x00f8, // 9-8-7-6-5
    0x007c, // 8-7-6-5-4
    0x003e, // 7-6-5-4-3
    0x001f, // 6-5-4-3-2
    0x100f, // A-5-4-3-2i
];
const STRAIGHTS_LEN: usize = STRAIGHTS.len(); 

const fn build_table(straight_start: u16, high_start: u16) -> [u16; 7937] {
    let mut table: [u16; 7937] = [0; 7937];

    let mut index = 0;
    while index < STRAIGHTS_LEN {
        table[STRAIGHTS[index]] = straight_start + index as u16;
        index += 1;
    };

    let mut rank = high_start;
    let mut mask = MAX_5_BIT_MASK;
    while mask >= MIN_5_BIT_MASK {
        if mask.count_ones() == 5 && table[mask] == 0 {
            table[mask] = rank;
            rank += 1;
        }
        mask -= 1;
    };
    table
}

// Straight Flushes: 1..=10, Flushes: 323..=1599
pub static FLUSHES: [u16; 7937] = build_table(1, 323);

// Straights: 1600..=1609, High Cards: 6186..=7462
pub static UNIQUE5: [u16; 7937] = build_table(1600, 6186);

#[inline]
fn find_fast(mut u: u32) -> usize {
    // 1. Bit-mixing (avalanche)
    u = u.wrapping_add(0xe91aaa35);
    u ^= u >> 16;
    u = u.wrapping_add(u << 8);
    u ^= u >> 4;

    // 2. Split into bucket index (b) and base index (a)
    let b = (u >> 8) & 0x1ff;              // 9 bits  -> 0..512
    let a = u.wrapping_add(u << 2) >> 19;  // 13 bits -> 0..8192

    // 3. Displace to resolve collisions
    (a ^ (HASH_ADJUST[b as usize] as u32)) as usize
}

pub fn eval_5(cards: [&Card; 5]) -> u16 {

}
