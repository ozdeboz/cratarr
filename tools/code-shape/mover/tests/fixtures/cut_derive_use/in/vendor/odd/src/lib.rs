//! An outside derive: it writes nothing.
use proc_macro::TokenStream;

#[proc_macro_derive(Odd)]
pub fn odd(_: TokenStream) -> TokenStream {
    TokenStream::new()
}
