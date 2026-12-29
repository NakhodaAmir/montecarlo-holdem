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
    │       ├── lib.rs
    │       ├── card.rs       # 32-bit packed card representation & parsing
    │       ├── deck.rs       # Stack-allocated deck & partial Fisher-Yates shuffle
    │       └── eval.rs       # Cactus Kev 7-card bitwise hand evaluator & lookup tables
    ├── mc-engine/            # Simulation engine: ranges, bunching, Monte Carlo loop, EV math
    │   ├── Cargo.toml
    │   └── src/
    │       ├── lib.rs
    │       ├── range.rs      # Player ranges, positions, and dead-card / bunching logic
    │       ├── sim.rs        # Pure Monte Carlo simulation hot loop
    │       └── ev.rs         # Post-processing: pot odds, EV (BB), profitability
    └── cli/                  # Binary entry point: CLI parsing, reporting, visualization
        ├── Cargo.toml
        └── src/
            └── main.rs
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
- [ ] Add `default-members = ["crates/cli"]` to root `Cargo.toml`
- [ ] Link `poker-core` in `crates/mc-engine/Cargo.toml`, and link `poker-core` & `mc-engine` in `crates/cli/Cargo.toml`

---

### Card & Deck Representation (`poker-core`)

**Design Specification:**
To avoid heap allocations and enable branch-minimal bitwise evaluation, represent every card as a `#[derive(Copy, Clone)]` 32-bit unsigned integer (`struct Card(u32)`) using the **Cactus Kev bit layout**:

```text
+--------+--------+--------+--------+
|xxxbbbbb|bbbbbbbb|cdhsrrrr|xxpppppp|
+--------+--------+--------+--------+
  Bits 16..28 (b)    = Rank bitmask (1 << rank_index; exactly one bit set)
  Bits 12..15 (cdhs) = Suit bitmask (Clubs=0x8000, Diamonds=0x4000, Hearts=0x2000, Spades=0x1000)
  Bits  8..11 (r)    = Rank index (2=0, 3=1, ..., T=8, J=9, Q=10, K=11, A=12)
  Bits  0..5  (p)    = Prime number for rank: [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41]
```

**Deck & Shuffling Strategy:**
Store the deck as a fixed-size, stack-allocated array `[Card; 52]` with an active length `len: usize`. Remove known/dead cards in $O(1)$ via swap-remove (or track live cards with a `u64` 52-bit mask). During each runout, use a **partial Fisher-Yates shuffle**: if a runout only needs $k$ cards (e.g., 5 board cards + opponent hole cards), only perform $k$ swaps rather than shuffling all 52 cards.

**Tasks:**
- [ ] Implement 32-bit packed `Card(u32)` newtype with constructors and bit-extraction helpers (`rank()`, `suit()`, `prime()`, `rank_bit()`)
- [ ] Implement string parsing (`FromStr` for `"As"`, `"Kd"`, `"Th"`) and `Display` formatting
- [ ] Implement stack-allocated `Deck` with $O(1)$ dead-card removal and fast reset between iterations
- [ ] Implement partial Fisher-Yates dealing using a fast non-cryptographic PRNG (`Xoshiro256++` / `SmallRng`)
- [ ] Write unit tests verifying bit layouts, uniqueness across all 52 cards, dead-card exclusion, and shuffle uniformity

---

### 7-Card Hand Evaluator (`poker-core`)

**Design Specification:**
A 5-card poker hand has **7,462 distinct equivalence classes**, ranked from `1` (Royal Flush, strongest) down to `7462` (7-5-4-3-2 offsuit, weakest). Lower integer scores represent stronger hands.

The Cactus Kev 5-card evaluation pipeline avoids sorting by exploiting the packed bitmask:
1. **Flush Check:** Compute `c1 & c2 & c3 & c4 & c5 & 0xF000`. If non-zero, all 5 cards share a suit. Compute `q = (c1 | c2 | c3 | c4 | c5) >> 16` and return `FLUSHES[q]`.
2. **Unique-Rank Check (Straights & High Cards):** If not a flush, look up `UNIQUE5[q]`. If non-zero, all 5 ranks are distinct—return that score immediately.
3. **Paired Hands (Pairs, Two Pair, Trips, Full House, Quads):** Multiply the prime byte of all 5 cards: `prod = (c1 & 0xFF) * (c2 & 0xFF) * (c3 & 0xFF) * (c4 & 0xFF) * (c5 & 0xFF)`. Because prime factorizations are unique, `prod` uniquely identifies the hand regardless of card order. Map `prod` to its rank via a perfect hash table (or binary search on a sorted static table).

For **7-card evaluation**, evaluate all $\binom{7}{5} = 21$ 5-card combinations and return the minimum score (or optimize with a 7-card lookup table once the 5-card evaluator is verified).

**Tasks:**
- [ ] Build or generate static Cactus Kev lookup tables (`FLUSHES`, `UNIQUE5`, and prime-product hash/lookup tables)
- [ ] Implement 5-card evaluator (`eval_5(cards: [Card; 5]) -> u16`)
- [ ] Implement 7-card evaluator (`eval_7(cards: [Card; 7]) -> u16`)
- [ ] Write unit tests covering all 9 hand categories (High Card through Royal Flush), kicker tie-breakers, exact split pots, and wheel straights (`A-2-3-4-5`)

---

### Game State, Ranges & Bunching (`mc-engine`)

**Design Specification:**
- **Range Pre-Computation:** Parse human-readable hand ranges (e.g., `AA`, `AKs`, `QQ+`, `T9s-76s`) into concrete 2-card combos *before* the simulation loop starts, filtering out any combos that conflict with known hero or board cards (blockers).
- **Bunching Effect Modeling:** When players fold preflop, their mucked hands are not uniformly random—they are skewed toward weaker, lower-ranked cards. Treating folded hands as dead cards (sampling them from folding ranges and masking them out of the deck) preserves the true conditional probability of higher cards appearing on the board or in remaining opponents' hands.

**Tasks:**
- [ ] Define table configuration structs (table size, player positions, active vs. folded seats, known board cards)
- [ ] Implement range parser and combo generator with blocker filtering
- [ ] Implement folded-seat dead-card sampling/masking to model the bunching effect
- [ ] Write unit tests verifying combo counts (e.g., 6 combos per pocket pair, 4 suited, 12 offsuit) and blocker exclusion

---

### Monte Carlo Engine (`mc-engine`)

**Design Specification:**
- **Zero-Copy & Stack-Allocated Invariant:** The inner hot loop must perform **zero heap allocations** (no `Vec::new`, `String`, or `Box` per iteration). Reuse stack-allocated buffers and pre-filtered range slices.
- **Strict Separation of Concerns:** Keep the hot loop mathematically pure—only deal, evaluate 7-card hands, and accumulate raw outcomes (`wins`, `tie_shares`, `iterations`). Do not put pot sizes, blinds, or EV math inside the simulation loop.
- **Split-Pot Accounting:** If $m$ active players tie for the minimum (best) score including hero, hero receives $1/m$ of a win (`tie_share += 1.0 / m as f64`).

**Tasks:**
- [ ] Implement the pure simulation hot loop returning a `SimResult { wins, tie_shares, iterations }` struct
- [ ] Support preflop (0 board cards), flop (3), turn (4), and river (5) starting states
- [ ] Support multi-way pots (heads-up up to 9-max full ring)
- [ ] Validate accuracy against known exact equities (e.g., `AA` vs `KK` preflop ≈ `81.9% / 18.1%`, `AKs` vs `QQ` ≈ `46.0% / 54.0%`)
- [ ] *(Optional)* Parallelize simulation batches across CPU cores with `rayon` using independent thread-local RNG seeds and map-reduce tallies

---

### Post-Processing & EV Layer (`mc-engine`)

**Design Specification:**
All financial calculations run once after the simulation finishes, using Big Blinds (BB) as the unit of account:

- **Raw Equity ($E$):**
  $$E = \frac{\text{wins} + \text{tie\_shares}}{\text{iterations}}$$
- **Pot Odds ($P_{\text{odds}}$):** The minimum equity required to break even on a call of size $C$ into a current pot of size $P$:
  $$P_{\text{odds}} = \frac{C}{P + C}$$
- **Expected Value ($\text{EV}$ in BB):**
  $$\text{EV} = E \cdot (P + C) - C$$
- **Profitability:** Calling is $+\text{EV}$ if and only if $\text{EV} > 0$ (equivalently, $E > P_{\text{odds}}$).

**Tasks:**
- [ ] Define financial input (`PotState { pot_bb, call_cost_bb, effective_stack_bb }`) and output (`EvReport`) structs
- [ ] Implement raw equity, pot odds, and EV (BB) calculations
- [ ] Implement calling profitability / break-even equity assessment
- [ ] Write unit tests verifying EV math edge cases (0% / 100% equity, exact break-even calls, multi-way split pots)

---

### CLI & Data Visualization (`cli`)
- [ ] Build CLI argument parser (e.g., `clap`) for hero hand, opponent ranges, positions, board cards, pot/call sizes in BB, and iteration count
- [ ] Format clean terminal summary tables displaying equity, pot odds, EV (BB), and simulation throughput (runouts/sec)
- [ ] Implement graphical data visualization for equity distributions and EV curves

---

### Benchmarking & Optimization
- [ ] Add `criterion` micro-benchmarks measuring 7-card evaluations/sec and full Monte Carlo runouts/sec
- [ ] Profile the hot loop (e.g., `perf` / `flamegraph`) to eliminate branch mispredictions, cache misses, or unintended allocations

---

## Future Implementations

- [ ] **MCCFR (Monte Carlo Counterfactual Regret Minimization)** (`crates/cfr-engine`)
