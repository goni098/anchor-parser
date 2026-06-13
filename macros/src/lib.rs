extern crate proc_macro;

mod codegen;
mod idl;

use proc_macro::TokenStream;
use quote::quote;

/// Generate a complete program module from an Anchor IDL JSON file.
///
/// Takes the path to the IDL JSON file as a string literal. Relative paths are
/// resolved by walking up from `CARGO_MANIFEST_DIR`. The generated module is
/// named after the IDL's `metadata.name`, falling back to the file name (without
/// extension) when that is absent.
///
/// # Generated items
///
/// - **`ID`** — the program's [`Pubkey`](solana_sdk::pubkey::Pubkey)
/// - **`types`** — shared structs, enums, and type aliases
/// - **`accounts`** — account structs with discriminator and deserialization
/// - **`events`** — event structs with `from_logs` / `from_cpi_logs` parsers
/// - **`instructions`** — builder functions → `Result<`[`Instruction`](solana_sdk::instruction::Instruction)`, io::Error>`
/// - **`constants`** — program constants
/// - **`utils`** — `Event` / `Account` wrapper enums
///
/// # Example
///
/// ```ignore
/// // Generates a module named after the IDL's `metadata.name`.
/// anchor_parser::declare_program!("idls/my_program.json");
///
/// // Use generated types:
/// use my_program::accounts::MyAccount;
/// use my_program::events::MyEvent;
/// use my_program::instructions;
/// ```
#[proc_macro]
pub fn declare_program(input: TokenStream) -> TokenStream {
    let path = syn::parse_macro_input!(input as syn::LitStr);
    match codegen::generate(&path.value()) {
        Ok(tokens) => tokens.into(),
        Err(err) => {
            let msg = err.to_string();
            quote! { compile_error!(#msg); }.into()
        }
    }
}
