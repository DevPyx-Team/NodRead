# block 0.1.6 (patched)

Copy of the `block` crate 0.1.6 by Steven Sheldon
(https://github.com/SSheldon/rust-block), MIT licence, used by the macOS
camera bindings of `nokhwa`.

Changes, both in `src/lib.rs`:
- the opaque `Class` type is a zero-sized `#[repr(C)]` struct instead of an
  uninhabited `enum`, which future Rust versions reject in an extern static
  ("static of uninhabited type");
- `extern` blocks and function types name their ABI (`extern "C"`), which
  current Rust asks for.
Wired in through `[patch.crates-io]` in the workspace `Cargo.toml`.
