# Rust

Used by: DropQueue, SensorLake (primary).

## Toolchain
| Purpose | Tool | Setting |
|---|---|---|
| Compiler | stable Rust pinned in `rust-toolchain.toml` (`channel`, `components = ["rustfmt","clippy"]`) | edition 2024 |
| Format | `cargo fmt --all --check` | `max_width = 100` |
| Lint | `cargo clippy --all-targets --locked -- -D warnings` | workspace lints: `clippy::pedantic` warn, `unwrap_used`, `expect_used`, `panic`, `todo`, `dbg_macro` deny outside tests; `unsafe_code = "forbid"` |
| Tests | `cargo test --locked` (optionally `cargo nextest`) | unit tests in-module, integration tests in `tests/` |
| Property tests | `proptest` | invariants, codecs, state machines |
| Supply chain | `cargo deny check` (licenses, advisories, duplicates) | allow-list licenses |
| Mutation | `cargo mutants` | core crates at milestone ends |
| Benchmarks | `criterion` | paired runs, reported with variance |

`verify` runs fmt, clippy and test when `Cargo.toml` exists. `Cargo.lock` is committed and protected.

## Design idioms
- Workspace of small crates split by responsibility: `domain` (pure), `app` (use cases), adapters (`http`, `db`, `storage`), binaries.
- Traits are ports owned by the consuming crate; adapters implement them; generics for hot paths, `dyn Trait` at the composition root.
- Newtypes for IDs, units and money; enums for closed variants; constructors that validate (parse, don't validate).
- Errors: `thiserror` enums in libraries, `anyhow` only in binaries; propagate with `?`; no panics on user input.
- Async with Tokio only in adapters and binaries; the domain stays synchronous and deterministic. Inject clock and RNG (`rand::rngs::StdRng::seed_from_u64`).
- Ownership over cloning; borrow in APIs, own in storage.

## Avoid
`unwrap`/`expect` outside tests, `unsafe` without an ADR, `#[allow(...)]` (the guard flags it), global mutable statics, `Rc<RefCell<_>>` webs, doc comments (`///`, `//!`) and other comments.

## Sources
The Rust Reference, Rust API Guidelines, Clippy lint list, docs for proptest, cargo-deny, cargo-mutants, criterion.
