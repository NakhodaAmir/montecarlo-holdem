# Monte Carlo Texas Hold'em Simulation Engine

A high-performance, zero-copy Texas Hold'em equity and Expected Value (EV) simulation engine written in Rust. Engineered around stack-allocated data structures, 32-bit packed card bitmasks, and Cactus Kev 7-card hand evaluation to simulate millions of runouts per second while modeling multi-player table dynamics, player positions, and the bunching effect.

---

## Workspace Structure

This project uses a **virtual Cargo workspace** to decouple low-level bitmask/evaluation primitives from simulation logic and user-facing presentation:

```text
montecarlo-holdem/
├── Cargo.toml                # Virtual workspace manifest
├── .gitignore
├── README.md
└── crates/
    ├── poker-core/           # Shared foundation: bitmasks, deck, hand evaluation
    │   ├── Cargo.toml
    │   └── src/
    │       ├── lib.rs        # Module declarations & public re-exports
    │       ├── card.rs       # 32-bit packed card representation & parsing
    │       ├── deck.rs       # Stack-allocated deck & partial Fisher-Yates shuffle
    │       └── eval.rs       # Cactus Kev 7-card bitwise hand evaluator & lookup tables
    ├── mc-engine/            # Simulation engine: ranges, bunching, Monte Carlo loop, EV math
    │   ├── Cargo.toml
    │   └── src/
    │       ├── lib.rs        # Module declarations & public re-exports
    │       ├── range.rs      # Player ranges, positions, and dead-card / bunching logic
    │       ├── sim.rs        # Pure Monte Carlo simulation hot loop
    │       └── ev.rs         # Post-processing: pot odds, EV (BB), profitability
    └── cli/                  # Binary entry point: CLI parsing, reporting, visualization
        ├── Cargo.toml
        └── src/
            └── main.rs       # Only file with fn main()
```

---

## Project Flow

1. **Initialization & Game State Setup:** Seed a fast PRNG and configure the table state (table size, positions, hero hand, opponent ranges, known board cards, folded seats, and pot/bet sizes in Big Blinds).
2. **Monte Carlo Simulation (The Hot Loop):** Execute millions of randomized runouts using a stack-allocated deck, partial Fisher-Yates shuffling, dead-card masking, and Cactus Kev bitwise 7-card evaluation to tally raw wins and ties.
3. **Post-Processing & EV Calculation:** Pass raw equity out of the hot loop into the financial layer to compute pot odds, Expected Value (EV) in Big Blinds (BB), and calling profitability.
4. **Output & Visualization:** Render terminal breakdowns and graphical plots of equity distributions and EV curves.

---

## Common Commands

```bash
# Run the CLI binary (requires default-members = ["crates/cli"] in root Cargo.toml)
cargo run --release

# Or target the CLI explicitly
cargo run -p cli --release

# Run all tests across the workspace
cargo test --workspace

# Run tests for a specific crate (with println! output visible)
cargo test -p poker-core -- --nocapture
cargo test -p mc-engine -- --nocapture

# Run a specific unit test
cargo test -p poker-core <test_name>
```

---

## Implementation Roadmap

### Workspace & Tooling
- [x] Initialize virtual Cargo workspace (`crates/poker-core`, `crates/mc-engine`, `crates/cli`)
- [x] Configure Git repository, SSH remote, and `.gitignore`
- [x] Add `default-members = ["crates/cli"]` to root `Cargo.toml`
- [x] Link `poker-core` in `crates/mc-engine/Cargo.toml`, and link `poker-core` & `mc-engine` in `crates/cli/Cargo.toml`

---

### Card Representation (`crates/poker-core/src/card.rs`)

**Design Specification:**
Represent every card as a `#[derive(Copy, Clone, Eq, PartialEq, Debug)]` 32-bit unsigned integer (`Card(u32)`) using the **Cactus Kev bit layout**:

```text
+--------+--------+--------+--------+
|xxxbbbbb|bbbbbbbb|cdhsrrrr|xxpppppp|
+--------+--------+--------+--------+
  Bits 16..28 (b)    = Rank bitmask (1 << rank_index; exactly one bit set)
  Bits 12..15 (cdhs) = Suit bitmask (Clubs=0x8000, Diamonds=0x4000, Hearts=0x2000, Spades=0x1000)
  Bits  8..11 (r)    = Rank index (2=0, 3=1, ..., T=8, J=9, Q=10, K=11, A=12)
  Bits  0..5  (p)    = Prime number for rank: [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41]
```

**Expected Interface & Behavior:**
```rust
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct Card(u32);

impl Card {
    pub const fn new(rank: u8, suit: u8) -> Self;
    pub const fn raw(self) -> u32;
    pub const fn rank(self) -> u8;      // 0..=12
    pub const fn suit(self) -> u8;      // 0..=3
    pub const fn prime(self) -> u32;    // 2..=41
    pub const fn rank_bit(self) -> u32; // 1 << rank
    pub const fn index(self) -> u8;     // 0..=51 (for 1u64 << card.index())
}

// Examples / Expectations:
// let ace_spades = Card::new(12, 3);     // Rank 12 = Ace, Suit 3 = Spades (0x1000)
// assert_eq!(ace_spades.rank(), 12);
// assert_eq!(ace_spades.prime(), 41);
// assert_eq!(ace_spades.rank_bit(), 1 << 12);
// assert_eq!(format!("{ace_spades}"), "As");
//
// assert_eq!("As".parse::<Card>().unwrap(), ace_spades);
// assert_eq!("Th".parse::<Card>().unwrap().rank(), 8); // Ten of Hearts
// assert!("1s".parse::<Card>().is_err());              // Invalid rank
// assert!("Ax".parse::<Card>().is_err());              // Invalid suit
```

**Tasks:**
- [x] Implement `Card(u32)` with `new`, field extractors, and `index()`
- [x] Implement `FromStr` (e.g., `"As"`, `"Kd"`, `"Th"`) and `Display`
- [x] Write unit tests verifying bit layouts, uniqueness across all 52 cards, and parse/display round-trips

---

### Deck & Shuffling (`crates/poker-core/src/deck.rs`)

**Design Specification:**
Store the deck as a fixed-size, stack-allocated array `[Card; 52]` with an active length `len: usize`. Remove known/dead cards in $O(1)$ via swap-remove. During each runout, use a **partial Fisher-Yates shuffle**: if a runout only needs $k$ cards, only perform $k$ swaps rather than shuffling all 52 cards.

**Deck — Zero-Allocation Partial Fisher-Yates Deck**

The Deck struct in poker-core is designed for high-frequency Monte Carlo simulations. Instead of allocating a Vec<Card> or rebuilding and reshuffling a full 52-card deck on every iteration, Deck stores all 52 cards in a fixed-size stack array ([Card; 52], 208 bytes) and uses a single len: usize cursor to partition the array into live, drawn, and dead zones.

**Memory Layout**

Every operation manipulates self.cards in-place via swaps, keeping all 52 cards permanently in L1 cache:
```text
Index:  0 ......................... 44 | 45 ....... 49 | 50 .. 51
        [     Live Deck (45 cards)     | Drawn (5)     | Dead (2) ]
                                       ^               ^
                                    len = 45      saved_len = 50
Live Deck (0..self.len): Cards available to be dealt.
Drawn (self.len..saved_len): Cards dealt during the current simulation iteration.
Dead (saved_len..52): Known cards already in play (e.g., hero's hole cards, villain's known cards, or the current board) that must never be dealt.
```
**API Reference**
- `Deck::default() -> Self`
Itializes a standard 52-card deck in canonical order with len = 52. No heap allocations occur.

- `Deck::remove(&mut self, card: Card)`
Removes a single known card from the live portion of the deck (0..self.len).

- `Deck::remove_mask(&mut self, dead_mask: u64)`
Removes multiple known cards in a single pass using a 52-bit bitmask (1u64 << card_id).

- `Deck::draw_n<R: Rng>(&mut self, n: usize, rng: &mut R) -> &[Card]`
Deals n uniformly random, distinct cards from the live deck without shuffling the remaining cards.

- `Deck::reset_len(&mut self, len: usize)`
Restores the live deck boundary to a previously saved length (self.len = len).

**Expected Interface & Behavior:**
```rust
pub struct Deck {
    cards: [Card; 52],
    len: usize,
}

impl Deck {
    pub fn default() -> Self;
    pub fn remove(&mut self, card: Card);
    pub fn remove_mask(&mut self, dead_mask: u64);
    pub fn draw_n<R: Rng>(&mut self, n: usize, rng: &mut R) -> &[Card];
    pub fn reset_len(&mut self, len: usize);
}

// Examples / Expectations:
// let mut deck = Deck::new();
// assert_eq!(deck.len(), 52);
//
// deck.remove("As".parse().unwrap());
// deck.remove("Kd".parse().unwrap());
// assert_eq!(deck.len(), 50);
//
// let runout = deck.draw_n(5, &mut rng); // Deals 5 distinct cards; neither As nor Kd can appear
// assert_eq!(runout.len(), 5);
// deck.reset_len(50);                    // Restores deck to 50 live cards for the next iteration
```

**Tasks:**
- [x] Implement stack-allocated `Deck` with $O(1)$ dead-card removal and fast reset
- [x] Implement partial Fisher-Yates dealing using a fast PRNG (`Xoshiro256++` / `SmallRng`)
- [x] Write unit tests verifying dead-card exclusion, no duplicate deals, and shuffle integrity

---

### 7-Card Hand Evaluator (`crates/poker-core/src/eval.rs`)

**Design Specification:**
A 5-card poker hand has **7,462 distinct equivalence classes**, ranked from `1` (Royal Flush, strongest) down to `7462` (7-5-4-3-2 offsuit, weakest). Lower integer scores represent stronger hands.

**5-Card Hand Evaluator Specification**


The 5-card hand evaluator implements Cactus Kev's equivalence-class ranking system paired with Paul Senzee's minimal perfect hash. Every 5-card poker hand maps to a 16-bit unsigned integer rank in the range `1` to `7462`, where **lower values indicate stronger hands** (`1` = Royal Flush, `7462` = 7-5-4-3-2 High Card).

**Equivalence Class Partitioning**


All lookup tables share a single unified ranking scale:


| Hand Category | Rank Range | Distinct Classes | Resolution Table |
| --- | --- | --- | --- |
| Straight Flush | 1 – 10 | 10 | `FLUSHES` |
| Four of a Kind | 11 – 166 | 156 | `HASH_VALUES` |
| Full House | 167 – 322 | 156 | `HASH_VALUES` |
| Flush | 323 – 1599 | 1,277 | `FLUSHES` |
| Straight | 1600 – 1609 | 10 | `UNIQUE5` |
| Three of a Kind | 1610 – 2467 | 858 | `HASH_VALUES` |
| Two Pair | 2468 – 3325 | 858 | `HASH_VALUES` |
| One Pair | 3326 – 6185 | 2,860 | `HASH_VALUES` |
| High Card | 6186 – 7462 | 1,277 | `UNIQUE5` |
| **Total** | **1 – 7462** | **7,462** | — |

**Rank Bit Mask**
```text
Bit Index:   12    11    10     9     8     7     6     5     4     3     2     1     0   | Hex    | Decimal (`q`) | Hand
Rank:         A     K     Q     J     T     9     8     7     6     5     4     3     2   |        |               |
Bit Value: 4096  2048  1024   512   256   128    64    32    16     8     4     2     1   |        |               |
Hex Value: 1000  0800  0400  0200  0100  0080  0040  0020  0010  0008  0004  0002  0001   |        |               |
--------------+---------------------------------------------------------------------------+--------+---------------+-------------------------
              1     1     1     1     1     0     0     0     0     0     0     0     0   | 0x1F00 | 7936          | A-K-Q-J-T (Max index)
              1     1     1     1     0     1     0     0     0     0     0     0     0   | 0x1E80 | 7808          | A-K-Q-J-9 (Best non-straight)
              1     0     0     0     0     0     0     0     0     1     1     1     1   | 0x100F | 4111          | A-5-4-3-2 (Wheel straight)
              0     0     0     0     0     0     0     1     0     1     1     1     1   | 0x002F |   47          | 7-5-4-3-2 (Worst 5-card hand)
              0     0     0     0     0     0     0     0     1     1     1     1     1   | 0x001F |   31          | 6-5-4-3-2 (Min 5-bit index)
              1     1     1     1     0     0     0     0     0     0     0     0     0   | 0x1E00 | 7680          | A-A-K-Q-J (Only 4 bits set -> 0)
```

**Lookup Tables**

| Lookup Tables | Dimension | Stored Values | Populated Entries |
|--|--|--|--|
| `FLUSHES` | 7,937 entries | <ul><li>`1 – 10`: Straight Flushes</li><li>`323 – 1599`: Non-straight Flushes</li><li>`0`: Unused slots (indices whose bitmask does not have exactly 5 bits set)</li></ul> | $\binom{13}{5} = 1,287$ non-zero entries |
| `UNIQUE5` | 7939 entries | <ul><li>`1600 – 1609`: Straights</li><li>`6186 – 7462`: High Cards</li><li>`0`: Sentinel value indicating duplicate ranks (fewer than 5 bits set), signaling fallback to the prime-product hash table</li></ul> | $\binom{13}{5} = 1,287$ non-zero entries |


**Compile-Time Generation (`FLUSHES` and `UNIQUE5`)**


Because Ace occupies the most significant rank bit (bit 12) and Two occupies the least significant bit (bit 0), the natural integer ordering of 13-bit masks matches descending poker hand strength for all non-straight hands (e.g., `A-K-Q-J-9` = `7808` down to `7-5-4-3-2` = `47`).


Both tables are constructed at compile time via the following specification:
1. Initialize all 7,937 entries to `0`.
2. Populate the 10 straight masks (`A-K-Q-J-T` down to `6-5-4-3-2`, followed by the wheel `A-5-4-3-2` at index `4111`) with sequential ranks starting at `1` (`FLUSHES`) or `1600` (`UNIQUE5`).
3. Iterate downward from index `7936` to `31`. For each index with a popcount of `5` and a current value of `0`, assign the next sequential rank starting at `323` (`FLUSHES`) or `6186` (`UNIQUE5`).


**`HASH_ADJUST` and `HASH_VALUES`**


Hands containing duplicate ranks (Quads, Full House, Three of a Kind, Two Pair, One Pair) cannot be distinguished by a rank bitmask alone. Instead, they are identified by the 32-bit product of the 5 cards' 6-bit rank primes. By the Fundamental Theorem of Arithmetic, each of the **4,888** paired hand classes maps to a unique prime product (up to $41^4 \times 37 \approx 1.04 \times 10^8$).


To avoid $O(\log n)$ binary search and branch mispredictions, Paul Senzee's minimal perfect hash maps all 4,888 prime products to collision-free indices in $O(1)$ time:
* **`HASH_ADJUST`:** 512 entries (`u16`). Stores precomputed XOR displacement values indexed by a 9-bit bucket derived from the hashed prime product.
* **`HASH_VALUES`:** 8,192 entries (`u16`). Maps the final collision-free 13-bit hash index directly to the hand's Cactus Kev rank (`11 – 322` and `1610 – 6185`).

The Cactus Kev 5-card evaluation pipeline avoids sorting by exploiting the packed bitmask:
1. **Flush Check:** Compute `c1 & c2 & c3 & c4 & c5 & 0xF000`. If non-zero, compute `q = (c1 | c2 | c3 | c4 | c5) >> 16` and return `FLUSHES[q]`.
2. **Unique-Rank Check (Straights & High Cards):** Look up `UNIQUE5[q]`. If non-zero, return that score immediately.
3. **Paired Hands (Pairs, Two Pair, Trips, Full House, Quads):** Multiply the prime bytes of all 5 cards and map the unique product to its rank via a perfect hash or static lookup table.

For **7-card evaluation**, evaluate all $\binom{7}{5} = 21$ 5-card combinations and return the minimum score.

**Expected Interface & Behavior:**
```rust
pub fn eval_5(cards: [Card; 5]) -> u16;
pub fn eval_7(cards: [Card; 7]) -> u16;

// Examples / Expectations (lower score = stronger hand):
// assert_eq!(eval_5(cards!("As Ks Qs Js Ts")), 1);     // Royal Flush (best possible)
// assert_eq!(eval_5(cards!("7c 5d 4h 3s 2c")), 7462);  // 7-high (worst possible)
//
// Wheel straight (A-2-3-4-5) beats Three of a Kind:
// assert!(eval_5(cards!("Ac 2d 3h 4s 5c")) < eval_5(cards!("Kh Kd Kc 9s 2d")));
//
// Exact tie (suits don't break ties):
// assert_eq!(eval_5(cards!("As Kh Qd Jc 9s")), eval_5(cards!("Ac Kd Qh Js 9c")));
//
// 7-card picks the best 5-card subset (ignores weaker 2 cards):
// assert_eq!(eval_7(cards!("As Ks Qs Js Ts 2c 3d")), 1);
```

**Tasks:**
- [ ] Build or generate static Cactus Kev lookup tables (`FLUSHES`, `UNIQUE5`, and prime-product hash/lookup tables)
- [ ] Implement `eval_5` and `eval_7`
- [ ] Write unit tests covering all 9 hand categories (High Card through Royal Flush), kicker tie-breakers, exact split pots, and wheel straights (`A-2-3-4-5`)

---

### Game State, Ranges & Bunching (`crates/mc-engine/src/range.rs`)

**Design Specification:**
- **Range Pre-Computation:** Parse human-readable hand ranges (e.g., `"AA, AKs, QQ+, T9s-76s"`) into concrete 2-card combos *before* the simulation loop starts, filtering out combos that conflict with known hero or board cards (blockers).
- **Bunching Effect Modeling:** Folded hands are skewed toward weaker, lower-ranked cards. Sampling folded seats from folding ranges and masking them out as dead cards preserves accurate conditional probabilities for remaining live hands and runouts.

**Expected Interface & Behavior:**
```rust
#[derive(Copy, Clone, Debug)]
pub struct HandCombo(pub Card, pub Card);

pub struct Range {
    combos: Vec<HandCombo>,
}

impl Range {
    pub fn filter_blockers(&self, dead_mask: u64) -> Self;
    pub fn sample<R: Rng>(&self, dead_mask: u64, rng: &mut R) -> Option<HandCombo>;
    pub fn len(&self) -> usize;
}

// Examples / Expectations:
// assert_eq!("AA".parse::<Range>().unwrap().len(), 6);         // 6 pocket-pair combos
// assert_eq!("AKs".parse::<Range>().unwrap().len(), 4);        // 4 suited combos
// assert_eq!("AKo".parse::<Range>().unwrap().len(), 12);       // 12 offsuit combos
// assert_eq!("QQ+".parse::<Range>().unwrap().len(), 18);       // QQ (6) + KK (6) + AA (6)
//
// Blocker filtering: if hero holds As, only 3 combos of AA remain (AhAd, AhAc, AdAc)
// let dead = 1u64 << "As".parse::<Card>().unwrap().index();
// assert_eq!("AA".parse::<Range>().unwrap().filter_blockers(dead).len(), 3);
```

**Tasks:**
- [ ] Define table configuration structs (table size, player positions, active vs. folded seats, known board cards)
- [ ] Implement `Range` parser (`FromStr`) and combo generator with blocker filtering
- [ ] Implement folded-seat dead-card sampling/masking to model the bunching effect
- [ ] Write unit tests verifying combo counts (6 per pocket pair, 4 suited, 12 offsuit) and blocker exclusion

---

### Monte Carlo Engine (`crates/mc-engine/src/sim.rs`)

**Design Specification:**
- **Zero-Copy & Stack-Allocated Invariant:** The inner hot loop must perform **zero heap allocations** (no `Vec::new`, `String`, or `Box` per iteration).
- **Strict Separation of Concerns:** Keep the hot loop mathematically pure—only deal, evaluate 7-card hands, and accumulate raw outcomes (`wins`, `tie_shares`, `iterations`). No pot sizes or EV math inside the loop.
- **Split-Pot Accounting:** If $m$ active players tie for the minimum (best) score including hero, hero receives $1/m$ of a win (`tie_shares += 1.0 / m as f64`).

**Expected Interface & Behavior:**
```rust
pub struct SimConfig {
    pub hero: [Card; 2],
    pub board: Vec<Card>,             // 0 (preflop), 3 (flop), 4 (turn), or 5 (river)
    pub villain_ranges: Vec<Range>,   // Active opponents
    pub folded_ranges: Vec<Range>,    // Folded seats for bunching effect
    pub iterations: u64,
    pub seed: u64,
}

#[derive(Copy, Clone, Debug)]
pub struct SimResult {
    pub wins: u64,
    pub tie_shares: f64,
    pub iterations: u64,
}

pub fn run_simulation(config: &SimConfig) -> SimResult;

// Examples / Expectations:
// Preflop AA vs KK (100,000+ iterations):
//   raw equity = (res.wins as f64 + res.tie_shares) / res.iterations as f64
//   expected: ~0.819 (± 0.005)
//
// Preflop AKs vs QQ (100,000+ iterations):
//   expected: ~0.460 (± 0.005)
//
// Same seed => exact same SimResult (deterministic reproducibility).
```

**Tasks:**
- [ ] Implement `SimConfig`, `SimResult`, and `run_simulation`
- [ ] Support preflop, flop, turn, and river starting states across heads-up and multi-way pots
- [ ] Validate accuracy against known exact equities (`AA` vs `KK`, `AKs` vs `QQ`)
- [ ] *(Optional)* Parallelize simulation batches across CPU cores with `rayon` using independent thread-local RNG seeds

---

### Post-Processing & EV Layer (`crates/mc-engine/src/ev.rs`)

**Design Specification:**
All financial calculations run once after the simulation finishes, using Big Blinds (BB) as the unit of account:

- **Raw Equity ($E$):**
  $$E = \frac{\text{wins} + \text{tie shares}}{\text{iterations}}$$
- **Pot Odds ($P_{\text{odds}}$):** Minimum equity required to break even on a call of size $C$ into a current pot of size $P$:
  $$P_{\text{odds}} = \frac{C}{P + C}$$
- **Expected Value ($\text{EV}$ in BB):**
  $$\text{EV} = E \cdot (P + C) - C$$
- **Profitability:** Calling is $+\text{EV}$ if and only if $\text{EV} > 0$ (equivalently, $E > P_{\text{odds}}$).

**Expected Interface & Behavior:**
```rust
#[derive(Copy, Clone, Debug)]
pub struct PotState {
    pub pot_bb: f64,
    pub call_cost_bb: f64,
    pub effective_stack_bb: f64,
}

#[derive(Copy, Clone, Debug)]
pub struct EvReport {
    pub equity: f64,
    pub pot_odds: f64,
    pub ev_bb: f64,
    pub is_profitable: bool,
}

pub fn compute_ev(sim: &SimResult, pot: &PotState) -> EvReport;

// Examples / Expectations:
// Pot = 15.0 BB, Call = 5.0 BB => Total Pot = 20.0 BB, Pot Odds = 5/20 = 0.25 (25%)
// If Equity = 0.40 (40%):
//   ev_bb = 0.40 * 20.0 - 5.0 = +3.0 BB
//   is_profitable = true
//
// If Equity = 0.20 (20%):
//   ev_bb = 0.20 * 20.0 - 5.0 = -1.0 BB
//   is_profitable = false
```

**Tasks:**
- [ ] Implement `PotState`, `EvReport`, and `compute_ev`
- [ ] Write unit tests verifying EV math edge cases (0% / 100% equity, exact break-even calls, multi-way split pots)

---

### CLI & Data Visualization (`crates/cli/src/main.rs`)

**Expected Usage & Output:**
```bash
cargo run --release -- \
  --hero AsKd \
  --villains "QQ+,AKs" \
  --board "Th9s2c" \
  --pot 15.0 \
  --call 5.0 \
  --iters 1000000
```

Expected terminal output includes:
- Simulation throughput (e.g., `1,000,000 iterations in 142 ms`)
- Hero raw equity %, win %, tie %
- Pot odds %, EV in BB, and `+EV Call` / `-EV Fold` verdict

**Tasks:**
- [ ] Build CLI argument parser (e.g., `clap`) for hero hand, opponent ranges, positions, board cards, pot/call sizes in BB, and iteration count
- [ ] Format clean terminal summary tables displaying equity, pot odds, EV (BB), and simulation throughput (runouts/sec)
- [ ] Implement graphical data visualization for equity distributions and EV curves

---

### Benchmarking & Optimization
- [ ] Add `criterion` micro-benchmarks measuring 7-card evaluations/sec and full Monte Carlo runouts/sec
- [ ] Profile the hot loop (e.g., `perf` / `flamegraph`) to eliminate branch mispredictions, cache misses, or unintended allocations

---

## Future Implementations

- [ ] **Project #1: MCCFR (Monte Carlo Counterfactual Regret Minimization)** (`crates/cfr-engine`)
