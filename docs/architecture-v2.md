# CADCraft architecture v2 — Budgeted Streaming Zero-Cost Modularity

**Status:** migration in progress (foundation laid: DOCC contracts, `cargo xtask contracts`).
**Base:** `main` @ 0.22.1: 12 library crates + 3 apps + xtask, ~57k lines of Rust; Rust 1.95,
edition 2024; egui 0.37 (wgpu), craft-libs.
**Regulation:** `v2.md` — Budgeted Streaming Zero-Cost Modularity: SMA, DOCC, proof-carrying hot
paths, adversarial budgeted compilation.

This document is the *target* shape of the code. `docs/architecture.md` describes the code as it
is today; the two converge phase by phase (see "Migration phases").

## 1. Module classes (SMA)

Every workspace crate declares its class in `[package.metadata.docc] class` and carries a DOCC
contract header at the top of `src/lib.rs` (or `src/main.rs`). `cargo xtask contracts` enforces
both; `cargo xtask layers` keeps the DAG acyclic.

| Class | Meaning | Crates |
|---|---|---|
| `core` | resident, hot path, no hidden IO/allocations/locks | `geom`, `color`, `doc`, `constraints`, `render` (display list), `engine` |
| `streamable` | cold branches with a lazy life cycle `probe → load_budgeted → execute → evict`; graceful shrinkage under budget pressure | `fonts` (faces on demand), `render::raster` (CPU plot/export), `io` (per-format branches), `ui-egui` (front end), `mcp` (agent endpoint) |
| `app` | entry-point assembly, no logic of its own | `cadcraft` (desktop), `cadcraft-cli`, `cadcraft-web` (WASM) |
| `tool` | dev-only workspace tooling | `xtask` |
| `dev-only` | tests/testkits | `cadcraft-testkit`, `egui_kittest` targets |

`streamable` in a single-binary product means **logical streaming**: `cfg`/feature gates, on-demand
data loading (font faces, formats, palettes), reusable buffers and background workers — not
`dlopen`/cdylib (that would break WASM and cross-platform builds).

## 2. DOCC contract header (v2 §1.4)

```rust
//! # DOCC contract
//! - **Class:** core | streamable | dev-only | app | tool
//! - **Purpose:** one or two sentences.
//! - **Non-goals:** what this crate must not do.
//! - **Invariants:** always-true properties of inputs/outputs.
//! - **Complexity & budget:** Big-O and the allocation/limit budget of key functions.
//! - **Ownership & residency:** who allocates/frees, class, eviction policy.
//! - **Thread-safety & degradation:** Thread-safe / Lock-free / Not thread-safe + behaviour under budget pressure.
```

## 3. Hot paths (core) and edge adapters

- Core: flat containers, SoA batches, linear sweeps, no indirect calls or allocations in tight
  loops (picking/R-tree, snap, display-list build, compare, tessellation, undo snapshot).
- Edge: JSON command params, file formats, UI events, agent input — parsed and validated into
  strict types before entering the core (`Parse, don't validate`). `Session::execute` runs under
  `catch_unwind` and restores the drawing.

## 4. Budget map (fixed limits in code; measured in CI)

| Area | Limit | Where |
|---|---|---|
| compare | `MAX_OBJECTS = 200_000`, `MAX_BLOCK_WORK = 1_000_000`, `MAX_LISTED = 1000`, `GRID = 32` | `engine::cmd::file::compare` |
| blocks/recursion | `MAX_BLOCK_DEPTH` | `doc` |
| drawing history | `MAX_SNAPSHOTS = 2000`, `MAX_UNPACKED = 512 MiB`, one background writer (FIFO), queue budget `MAX_QUEUED_BYTES = 64 MiB`: over it a version is skipped with a note on the command line, the save itself never waits or fails; the save's `Vec<u8>` is moved into the writer job, not copied | `engine::cmd::file::omni::snap` |
| spatial queries | `SpatialIndex::query_into` fills a caller-owned `Vec<u32>`: 0 allocations per query when its capacity covers the candidates (differential + no-realloc test against `query`); `query_at_most` cap and `top_down` budget bound the work | `engine::spatial` |
| arrays | max array element count (refused above) | `sysvars` |
| WASM bundle | ≤ 14 MB raw / ≤ 6 MB gz | `packaging/web` |
| Zero-cost rule | a feature that breaks a budget redesigns the data structure, not a cache | review checklist |

## 5. Testing and fuzzing (edge segment is mandatory)

- CI: `cargo xtask ci` — fmt, clippy `-D warnings`, tests, i18n, assets, layers, contracts, wasm.
- Boundary tests on every cap (0/1/N−1/N/N+1).
- Property-based: DXF round-trip `decode(encode(x)) == x`; version-name parse/format round-trip.
- Fuzz targets: DXF tag parser (ASCII + binary), history name parser and gzip unpacker,
  DWG byte bridge. Any crash becomes a regression test in the corpus.
- Differential: naive object matcher vs optimised `compare::diff` on the corpus.

## 6. Arithmetic and memory policy

- `unsafe` is forbidden; no panics in production paths.
- Classify numeric operations: `proven-bounded` (ACI table, checked buffer walks), `checked`
  (handles, sizes/offsets from files), `saturating` (UI geometry), `wrapping` only with a
  documented domain reason. Check divisors and shifts explicitly in the edge layer.

## 7. Conflicts named

| Conflict | Decision |
|---|---|
| Native Windows 7 vs Rust 1.95 / edition 2024 / wgpu DX12 | A native Win7 port would need Rust ≤ 1.77.2 (edition 2021, no let-chains) and a GDI/GL UI — not compatible with this codebase. **Windows 7 is served by the WASM build** (`cadcraft-web`, WebGL2) + a tiny Win7-compatible local static server (Rust 1.77.2, `std::net`, `win7/`), opened in Chrome 109 / Firefox 115 ESR. |
| streamable as dynamic loading vs single binary/WASM | Logical streaming (lazy data/branches, workers, buffers), not dyld. |
| zero-copy everywhere vs JSON at the command boundary | JSON stays in the edge adapter; the core takes strict types. |

## 8. Migration phases (each leaves the tree building and CI green)

1. **F0 (done):** `xtask contracts` gate, DOCC headers + classes on all 14 workspace crates, this doc.
2. **F1 (in progress):** hot paths in `geom`/`doc`/`engine::spatial`/`compare` — zero allocation
   queries, SoA batches, budgets asserted in tests/benchmarks. Done: `SpatialIndex::query_into`
   (caller-owned buffer, no reallocation when it fits; differential test against `query`).
3. **F2 (in progress):** streamable workers — bounded history queue (byte budget, graceful skip),
   zero-copy handoff of the save bytes into the writer job; font face TTL eviction, per-format IO
   branches, MCP as an attachable endpoint. Done: history queue budget + zero-copy handoff.
4. **F3:** fuzz targets and property/differential tests (§5).
5. **F4 (done for Windows 7):** WASM bundle built from the v2 branch + Win7 server + launcher,
   verified in a browser (Cyrillic glyphs via embedded BIZ UDPGothic, TTF/OTF/TTC picked or
   dropped from the machine, DXF CP1251/UTF-8 round-trip intact).
