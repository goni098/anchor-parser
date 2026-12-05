# anchor-parser

[![Crates.io](https://img.shields.io/crates/v/anchor-parser.svg)](https://crates.io/crates/anchor-parser)
[![docs.rs](https://docs.rs/anchor-parser/badge.svg)](https://docs.rs/anchor-parser)
[![MIT License](https://img.shields.io/crates/l/anchor-parser.svg)](https://github.com/goni098/anchor-parser/blob/main/LICENSE)

Generate Rust types and helpers from [Anchor](https://www.anchor-lang.com/) IDL
JSON files using types from `solana-pubkey` and `solana-instruction`.

## Features

- **Accounts** — Structs with discriminator constants and deserialization
  (Borsh & bytemuck/zero-copy).
- **Events** — Structs with `from_logs` (`emit!`) and `from_cpi_logs`
  (`emit_cpi!`) parsers for Borsh and Bytemuck payloads.
- **Instructions** — Builder functions that return
  `solana_instruction::Instruction`.
- **Types** — Shared structs, enums, and type aliases from the IDL.
- **Constants** — Program constants with doc comments.
- **Utils** — `Event` and `Account` wrapper enums for generic parsing across
  all program types.

## Installation

```toml
[dependencies]
anchor-parser = "5.1.0"
```

## Quick start

1. Place an Anchor IDL JSON file somewhere under your crate (e.g. an `idls/`
   directory at your crate root):

```
my-crate/
├── Cargo.toml
├── idls/
│   └── my_program.json
└── src/
    └── main.rs
```

2. Declare the program by pointing the macro at the IDL file:

```rust
use anchor_parser::declare_program;

declare_program!("idls/my_program.json");
```

The generated module is named after the IDL's `metadata.name` (falling back to
the file name when that is absent). The path is relative to your crate and is
resolved by walking up to the workspace root, so the examples below assume the
IDL's `metadata.name` is `my_program`. This generates a `my_program` module with
the following sub-modules:

| Module | Contents |
|--------|----------|
| `my_program::accounts` | Account structs with `DISCRIMINATOR` and `from_account_data` |
| `my_program::events` | Event structs with `from_logs` and `from_cpi_logs` |
| `my_program::instructions` | Builder functions → `Instruction` |
| `my_program::types` | Shared structs, enums, type aliases |
| `my_program::constants` | Program constants |
| `my_program::utils` | `Event` / `Account` wrapper enums |

The program ID is available as `my_program::ID`.

## WebAssembly

Enable the `wasm` feature to declare support for `wasm32-unknown-unknown` in
your application:

```toml
[dependencies]
anchor-parser = { version = "5.1", features = ["wasm"] }
```

Use `declare_program!` the same way as on native targets. Cargo selects the
WASM-compatible dependencies by target, so the feature is optional. On
`wasm32-unknown-unknown`, `anchor-parser` leaves Solana's optional `rand`
feature disabled. If the application enables it through another dependency,
configure the random number backend in the application.

## Usage

### Accounts

```rust
use my_program::accounts::MyAccount;

// Deserialize from raw account data (discriminator + payload)
let account = MyAccount::from_account_data(&raw_bytes)?;

// Check discriminator
assert_eq!(MyAccount::DISCRIMINATOR, [/* 8 bytes */]);
```

### Events

```rust
use my_program::events::SwapEvent;

// Parse events from emit! logs (base64-encoded "Program data:" log lines)
let events = SwapEvent::from_logs(&log_messages);

// Parse events from emit_cpi! inner instruction data (bs58-encoded)
let cpi_events = SwapEvent::from_cpi_logs(&inner_instruction_data);
```

Both methods accept any `IntoIterator<Item = I> where I: AsRef<str>` —
vec, slice, array, iterator, `&[String]`, `&[&str]`, etc.

### Event & Account enums

The `utils` module provides wrapper enums that try all known discriminators:

```rust
use my_program::utils::{Event, Account};

// Parse any program event from logs
let events: Vec<Event> = Event::from_logs(&log_messages);
let events: Vec<Event> = Event::from_cpi_logs(&log_messages);

match &events[0] {
    Event::SwapEvent(e) => println!("swap amount: {}", e.amount_0),
    Event::PoolCreatedEvent(e) => println!("new pool: {}", e.pool_state),
    _ => {}
}

// Parse any program account from raw data
let account: Account = Account::parse(&raw_bytes)?;
```

### Instructions

```rust
use my_program::instructions;

let ix = instructions::swap(
    &my_program::ID,
    &instructions::SwapAccounts {
        payer: wallet.pubkey(),
        pool_state: pool_address,
        // ...
    },
    amount,
    min_out,
);
// ix: solana_instruction::Instruction
```

### Constants

```rust
use my_program::constants;

let fee = constants::FEE_DENOMINATOR; // u64
let prefix = constants::POOL_PREFIX;  // &[u8]
```

## `from_logs` vs `from_cpi_logs`

| Method | Source | Input | Decoding |
|--------|--------|-------|----------|
| `from_logs` | `emit!` | Transaction log messages | Base64-decodes `"Program data: <base64>"` lines, matches the IDL discriminator, and decodes the event payload |
| `from_cpi_logs` | `emit_cpi!` | Inner instruction data strings | Base58-decodes the input, skips the 8-byte CPI event tag, matches the IDL discriminator, and decodes the event payload |

Both methods share the same generic signature:

```rust
pub fn from_logs<T, I>(logs: T) -> Vec<Self>
where
    T: IntoIterator<Item = I>,
    I: AsRef<str>,
```

### How `emit_cpi!` events work

Anchor's `emit_cpi!` emits events as **self-CPI inner instructions**.
The instruction data is laid out as:

```text
[8 bytes: Anchor CPI event tag] [event discriminator] [event payload]
```

To use `from_cpi_logs`, pass the **bs58-encoded inner instruction data** strings
(not log messages) from instructions targeting your program.

## Supported serialization formats

| Format | Accounts | Events |
|--------|----------|--------|
| Borsh | ✅ | ✅ |
| Bytemuck (zero-copy) | ✅ | ✅ |
| Bytemuck-unsafe (packed) | ✅ | — |

Event parsers select the decoder from the matching `types[]` entry in the IDL.
Borsh is the default when `serialization` is omitted. Bytemuck events must
have a layout that passes `Pod` validation at compile time and a payload that
matches that layout's size exactly. This includes Anchor v2's
`#[event(bytemuck)]` for compatible layouts.

## IDL compatibility

Supports Anchor IDL spec 0.1.0. The generated module takes its name from
`metadata.name` and falls back to the IDL file name without `.json`.

## Tests

```sh
cargo test
```

The test suite includes four real-world program IDLs and a Bytemuck event fixture:

| Program | IDL | Tests |
|---------|-----|-------|
| Pumpfun | `idls/pumpfun.json` | 49 |
| Meteora DAMM v2 | `idls/meteora_damm_v2.json` | 84 |
| Meteora DLMM | `idls/meteora_dlmm.json` | 112 |
| Raydium CLMM | `idls/raydium_clmm.json` | 64 |
| Bytemuck event | `idls/bytemuck_event.json` | 2 |

## License

MIT
