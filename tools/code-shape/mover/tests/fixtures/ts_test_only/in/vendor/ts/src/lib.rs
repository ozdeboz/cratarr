//! A stand-in for ts-rs: its derive writes nothing, and takes its attributes.
use proc_macro::TokenStream;

#[proc_macro_derive(TS, attributes(ts))]
pub fn ts(_: TokenStream) -> TokenStream {
    TokenStream::new()
}
