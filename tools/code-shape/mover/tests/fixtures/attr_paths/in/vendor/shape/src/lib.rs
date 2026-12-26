//! An outside derive reading a type written in a string, as ts-rs reads `#[ts(as = "...")]`: each must name a type where
//! the derive is.
use proc_macro::{Delimiter, TokenStream, TokenTree};

#[proc_macro_derive(Shape, attributes(ts))]
pub fn shape(input: TokenStream) -> TokenStream {
    let mut out = String::new();
    types(input, &mut out);
    out.parse().expect("the types written")
}

/// Each `ts(as = "T")` in the tokens: a constant naming `T`.
fn types(tokens: TokenStream, out: &mut String) {
    let trees: Vec<TokenTree> = tokens.into_iter().collect();
    for (i, tree) in trees.iter().enumerate() {
        let TokenTree::Group(group) = tree else { continue };
        let named = i > 0 && matches!(&trees[i - 1], TokenTree::Ident(n) if n.to_string() == "ts");
        if named && group.delimiter() == Delimiter::Parenthesis {
            let inner: Vec<TokenTree> = group.stream().into_iter().collect();
            for w in inner.windows(3) {
                if let [TokenTree::Ident(k), TokenTree::Punct(p), TokenTree::Literal(l)] = w
                    && k.to_string() == "as"
                    && p.as_char() == '='
                {
                    let ty = l.to_string();
                    let ty = ty.trim_matches('"');
                    out.push_str(&format!("const _: ::core::marker::PhantomData<{ty}> = ::core::marker::PhantomData;\n"));
                }
            }
        }
        types(group.stream(), out);
    }
}
