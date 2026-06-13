# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

`anchor-parser` is a procedural macro that generates Rust types and helpers from
[Anchor](https://www.anchor-lang.com/) IDL JSON files, depending only on
`solana-sdk` (v3) — **never** on `anchor-lang`. The user-facing entry point is
`declare_program!(name)`, which expands into a module containing accounts,
events, instructions, types, constants, and `utils` wrapper enums.

## Workspace layout

Three-crate Cargo workspace (`resolver = "2"`, `edition = "2024"`):

- **`anchor-parser/`** — the public runtime crate. Re-exports the macro, defines
  the `AccountDeserialize` trait, and exposes the `__private` module (hidden
  helpers the generated code calls: borsh/bytemuck re-exports, `base64_decode`,
  `bs58_decode`, `bytemuck_read`). The integration tests live in
  `anchor-parser/tests/`.
- **`macros/`** — the `proc-macro` crate (`anchor-parser-macros`) where all real
  logic lives. Published but documented as "do not use directly."
- **`examples/`** — non-published example binary (`publish = false`).

IDL fixtures live in **`idls/`** at the workspace root. The macro locates them
by walking **up** from `CARGO_MANIFEST_DIR` looking for `idls/{name}.json`, so
both the example crate and the test crate resolve to the same root `idls/`
directory. `declare_program!(meteora_dlmm)` ⇒ reads `idls/meteora_dlmm.json` and
creates a module named `meteora_dlmm`.

## Code generation pipeline

`macros/src/lib.rs` (`declare_program`) → `codegen::generate` →
per-section generators. The flow:

1. **`idl.rs`** — `serde` `Deserialize` structs modelling the Anchor IDL spec
   (0.1.0). `IdlType` is the central enum (primitives, `Option`/`Vec`/`Array`,
   `Defined { name, generics }`, `Generic`). Type defs carry a `serialization`
   field (`Borsh` / `Bytemuck` / `BytemuckUnsafe` / `Custom`) and optional
   `repr`/`generics` — these drive which deserialization code is emitted.
2. **`codegen/mod.rs`** — `generate()` loads the IDL, decodes the program address
   (bs58 → 32 bytes → `Pubkey::new_from_array`), then stitches together the
   sub-module token streams in one `quote!`. `load_idl()` does the upward
   directory walk.
3. **`codegen/common.rs`** — shared helpers, most importantly
   `convert_idl_type_to_tokens(ty, is_const)` (IDL type → `syn`/token type) and
   the struct/enum/type-alias emitters. `is_const` switches `String`→`&'static
   str` and `Bytes`→`&'static [u8]`. This is the file to touch when adding type
   support.
4. **`codegen/{accounts,events,instructions,constants,types,utils}.rs`** — one
   file per generated sub-module. `utils.rs` builds the `Event` / `Account`
   wrapper enums that try every known discriminator for generic parsing.

Generated runtime behaviour the codegen must preserve:
- **Accounts**: `DISCRIMINATOR` const + `from_account_data` (checks length and
  discriminator, then borsh- or bytemuck-deserializes the payload).
- **Events**: `from_logs` (scans `"Program data: <base64>"` lines, base64-decode,
  skip 8-byte discriminator, borsh) and `from_cpi_logs` (bs58-decode inner-ix
  data, skip 16 bytes = 8-byte CPI tag + 8-byte discriminator, borsh).
- **Instructions**: builder fns returning `Result<Instruction, std::io::Error>`.

## Build / test / run

```sh
cargo build                          # build whole workspace
cargo test                           # run all integration tests (~306)
cargo test --test pumpfun            # one IDL's test file
cargo test --test pumpfun -- <name>  # a single test by name
cargo run -p anchor-parser-example   # run the example binary
```

Tests are organized one file per program under `anchor-parser/tests/`
(`pumpfun.rs`, `meteora.rs`, `meteora_dlmm.rs`, `raydium.rs`); each starts with
`declare_program!(...)` against a fixture in `idls/`. Adding a new IDL fixture +
a new test file is the standard way to add coverage.

## Conventions specific to this repo

- **Codegen must never `unwrap`/`expect`/`panic`.** Propagate with `Result`
  instead — e.g. instruction builders return `Result<Instruction, io::Error>`
  rather than panicking on serialization failure. Macro-level failures should
  surface as `compile_error!` (see `declare_program`'s error arm), not panics.
- `u256`/`i256` have no native Rust type and are emitted as `[u8; 32]`.
- The generated module is wrapped in
  `#[allow(dead_code, unused_imports, unused_variables, clippy::all)]` — don't
  rely on the consumer's lint settings.
- `expand.rs` at the repo root is a large `cargo expand` dump kept for inspecting
  generated output; it is not part of the build.

## When changing the macro

Because output is generated Rust, verify by **expanding and compiling**, not by
reading tokens alone:

```sh
cargo expand -p anchor-parser-example   # inspect generated code (requires cargo-expand)
cargo test                              # confirm all four real IDLs still compile + pass
```

`anchor-parser` and `anchor-parser-macros` are versioned in lockstep (the runtime
crate pins the macro crate by exact `version`). Bump both together and update the
version strings in `README.md` and the crate-level docs in `anchor-parser/src/lib.rs`.
