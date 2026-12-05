use quote::{format_ident, quote};

use super::common::{gen_discriminator, gen_type_def};
use crate::idl::{Idl, IdlSerialization};

/// Generate the `events` module with event types, discriminators, and `from_logs`.
pub fn gen_events_mod(idl: &Idl) -> proc_macro2::TokenStream {
    let events = idl.events.iter().map(|ev| {
        let name = format_ident!("{}", ev.name);
        let disc = gen_discriminator(&ev.discriminator);
        let disc_len = ev.discriminator.len();

        let Some(ty_def) = idl.types.iter().find(|ty| ty.name == ev.name) else {
            let msg = format!(
                "IDL error: event '{}' has no corresponding type definition in idl.types",
                ev.name
            );
            return quote! { compile_error!(#msg); };
        };

        let struct_def = gen_type_def(ty_def, &idl.types);

        let (derive, decode_payload) = match &ty_def.serialization {
            IdlSerialization::Borsh => (
                quote!(),
                quote!(::anchor_parser::__private::BorshDeserialize::try_from_slice(payload).ok()),
            ),
            IdlSerialization::Bytemuck => (
                quote! {
                    #[derive(
                        ::anchor_parser::__private::bytemuck::Zeroable,
                        ::anchor_parser::__private::bytemuck::Pod
                    )]
                    #[bytemuck(crate = "::anchor_parser::__private::bytemuck")]
                },
                quote! {
                    if payload.len() != ::std::mem::size_of::<Self>() {
                        return None;
                    }
                    Some(::anchor_parser::__private::bytemuck_read(payload))
                },
            ),
            serialization => {
                let msg = format!(
                    "IDL error: event '{}' uses unsupported serialization {serialization:?}",
                    ev.name
                );
                return quote! { compile_error!(#msg); };
            }
        };

        quote! {
            #derive
            #struct_def

            impl #name {
                pub const DISCRIMINATOR: [u8; #disc_len] = #disc;

                pub(super) fn decode(data: &[u8]) -> Option<Self> {
                    let payload = data.strip_prefix(Self::DISCRIMINATOR.as_slice())?;
                    #decode_payload
                }

                /// Parse all occurrences of this event from `emit!` log lines.
                ///
                /// Matches every `"Program data: <base64>"` line regardless of
                /// which program emitted it.
                pub fn from_logs<T, I>(logs: T) -> Vec<Self>
                where
                    T: IntoIterator<Item = I>,
                    I: AsRef<str>,
                {
                    logs.into_iter()
                        .filter_map(|log| {
                            let data_str = log.as_ref().strip_prefix("Program data: ")?;
                            let data = ::anchor_parser::__private::base64_decode(data_str)?;
                            Self::decode(&data)
                        })
                        .collect()
                }

                /// Parse all occurrences of this event from `emit_cpi!` inner
                /// instruction data.
                ///
                /// Each entry should be the **bs58-encoded `data`** field from
                /// an inner instruction (i.e.
                /// `tx.meta.innerInstructions[].instructions[].data`).
                ///
                /// The expected binary layout is:
                /// `[8-byte CPI event tag][event discriminator][event payload]`
                pub fn from_cpi_logs<T, I>(logs: T) -> Vec<Self>
                where
                    T: IntoIterator<Item = I>,
                    I: AsRef<str>,
                {
                    const CPI_TAG_LEN: usize = 8;
                    logs.into_iter()
                        .filter_map(|log| {
                            let raw = ::anchor_parser::__private::bs58_decode(log.as_ref())?;
                            Self::decode(raw.get(CPI_TAG_LEN..)?)
                        })
                        .collect()
                }
            }
        }
    });

    quote! {
        /// Program event types.
        pub mod events {
            use ::anchor_parser::__private::*;
            #[allow(unused_imports)]
            use super::types::*;

            #(#events)*
        }
    }
}
