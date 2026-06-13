mod accounts;
mod common;
mod constants;
mod events;
mod instructions;
mod types;
mod utils;

use heck::ToSnakeCase;
use quote::{format_ident, quote};
use std::path::{Path, PathBuf};

use crate::idl::Idl;

/// Load the IDL JSON at `path` and generate the complete program module.
///
/// The module is named after the IDL's `metadata.name`, falling back to the
/// file name (without extension) when that is absent.
pub fn generate(path: &str) -> Result<proc_macro2::TokenStream, Box<dyn std::error::Error>> {
    let (idl, resolved_path) = load_idl(path)?;

    let mod_name = format_ident!("{}", module_name(&idl, &resolved_path)?);

    // Decode program address to bytes for Pubkey::new_from_array
    let address_bytes = bs58::decode(&idl.address)
        .into_vec()
        .map_err(|e| format!("Invalid program address '{}' in IDL: {}", idl.address, e))?;
    if address_bytes.len() != 32 {
        return Err(format!(
            "Program address must be 32 bytes, got {}",
            address_bytes.len()
        )
        .into());
    }
    let addr_bytes = address_bytes.iter().copied();

    let types_mod = types::gen_types_mod(&idl);
    let accounts_mod = accounts::gen_accounts_mod(&idl);
    let events_mod = events::gen_events_mod(&idl);
    let instructions_mod = instructions::gen_instructions_mod(&idl);
    let constants_mod = constants::gen_constants_mod(&idl);
    let utils_mod = utils::gen_utils_mod(&idl);

    let output = quote! {
        #[allow(dead_code, unused_imports, unused_variables, clippy::all)]
        pub mod #mod_name {
            /// Program ID.
            pub const ID: ::anchor_parser::__private::Pubkey =
                ::anchor_parser::__private::Pubkey::new_from_array([#(#addr_bytes),*]);

            #types_mod
            #accounts_mod
            #events_mod
            #instructions_mod
            #constants_mod
            #utils_mod
        }
    };

    Ok(output)
}

/// Find and parse the IDL JSON file, returning the parsed IDL and the path it
/// was resolved to.
///
/// Absolute paths are read directly. Relative paths are resolved by joining
/// them against each ancestor of `CARGO_MANIFEST_DIR`, walking upward (so a
/// sub-crate can reference an IDL placed at the workspace root).
fn load_idl(path: &str) -> Result<(Idl, PathBuf), Box<dyn std::error::Error>> {
    let requested = Path::new(path);

    let resolved = if requested.is_absolute() {
        requested.exists().then(|| requested.to_path_buf())
    } else {
        let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").map_err(
            |_| "CARGO_MANIFEST_DIR not set. This macro must be invoked during cargo build.",
        )?;
        let mut dir = PathBuf::from(&manifest_dir);
        loop {
            let candidate = dir.join(requested);
            if candidate.exists() {
                break Some(candidate);
            }
            if !dir.pop() {
                break None;
            }
        }
    };

    let idl_path = resolved.ok_or_else(|| {
        format!("Could not find IDL file '{path}'. Searched from CARGO_MANIFEST_DIR upward.")
    })?;

    let content = std::fs::read_to_string(&idl_path)
        .map_err(|e| format!("Failed to read IDL file '{}': {}", idl_path.display(), e))?;
    let idl: Idl = serde_json::from_str(&content)
        .map_err(|e| format!("Failed to parse IDL file '{}': {}", idl_path.display(), e))?;
    Ok((idl, idl_path))
}

/// Derive the generated module's name from the IDL's `metadata.name`, falling
/// back to the file name (without extension). The result is snake-cased and made
/// a valid Rust identifier.
fn module_name(idl: &Idl, resolved_path: &Path) -> Result<String, Box<dyn std::error::Error>> {
    let from_metadata = idl
        .metadata
        .as_ref()
        .and_then(|m| m.name.as_deref())
        .map(str::trim)
        .filter(|n| !n.is_empty());

    let raw = match from_metadata {
        Some(name) => name.to_string(),
        None => resolved_path
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or_else(|| {
                format!(
                    "IDL '{}' has no metadata.name and its file name is not valid UTF-8.",
                    resolved_path.display()
                )
            })?
            .to_string(),
    };

    let mut name = raw.to_snake_case();
    if name.is_empty() {
        return Err(format!(
            "Could not derive a module name for IDL '{}'.",
            resolved_path.display()
        )
        .into());
    }
    // A Rust identifier may not start with a digit.
    if name.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        name.insert(0, '_');
    }
    Ok(name)
}
