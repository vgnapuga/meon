//! Parse the optional `api { ... }` section of a grammar.

use proc_macro2::{Spacing, TokenStream, TokenTree};

use crate::{
    cursor::Cursor,
    error::{Error, Result},
};

pub(crate) struct Api {
    pub(crate) finds: bool,
    pub(crate) context_finds: bool,
    pub(crate) unchecked: bool,
}

impl Default for Api {
    fn default() -> Self {
        Self {
            finds: true,
            context_finds: true,
            unchecked: true,
        }
    }
}

impl Api {
    pub(crate) fn parse(tokens: TokenStream) -> Result<Self> {
        let mut cursor = Cursor::new(tokens);
        let mut finds = None;
        let mut context_finds = None;
        let mut unchecked = None;

        while cursor.peek().is_some() {
            let span = cursor.span();
            let name = cursor.peek_str().unwrap_or_default();
            let setting = match name.as_str() {
                "generate_finds" => &mut finds,
                "generate_context_finds" => &mut context_finds,
                "generate_unchecked" => &mut unchecked,
                _ => return Err(Error::new(span, "expected an API generation setting")),
            };
            if setting.is_some() {
                return Err(Error::new(span, format!("`{name}` is set twice")));
            }
            cursor.advance();
            if !matches!(
                cursor.peek(),
                Some(TokenTree::Punct(p)) if p.as_char() == '=' && p.spacing() == Spacing::Alone
            ) {
                return Err(Error::new(
                    cursor.span(),
                    format!("expected `=` after `{name}`"),
                ));
            }
            cursor.advance();
            let value = cursor.next_ident("API setting value")?;
            if value != "true" && value != "false" {
                return Err(Error::new(
                    value.span(),
                    format!("expected `true` or `false` for `{name}`"),
                ));
            }
            *setting = Some((value == "true", span));
            match cursor.peek() {
                None => break,
                Some(TokenTree::Punct(p)) if matches!(p.as_char(), ',' | ';') => cursor.advance(),
                _ => {
                    return Err(Error::new(
                        cursor.span(),
                        "expected `,` or `;` between API settings",
                    ));
                }
            }
        }

        let finds = finds.map_or(true, |(value, _)| value);
        if let Some((true, span)) = context_finds.filter(|_| !finds) {
            return Err(Error::new(
                span,
                "`generate_context_finds = true` requires `generate_finds = true`",
            ));
        }
        Ok(Self {
            finds,
            context_finds: context_finds.map_or(finds, |(value, _)| value),
            unchecked: unchecked.map_or(true, |(value, _)| value),
        })
    }
}

#[cfg(test)]
mod tests {
    use quote::quote;

    use super::*;

    #[test]
    fn rejects_context_without_finders() {
        let Err(error) = Api::parse(quote! {
            generate_context_finds = true,
            generate_finds = false,
        }) else {
            panic!("context was accepted without finders");
        };
        assert!(
            error
                .to_compile_error()
                .to_string()
                .contains("`generate_context_finds = true` requires `generate_finds = true`")
        );
    }
}
