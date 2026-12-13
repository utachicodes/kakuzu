//! Proc macros for Kakuzu: the `html!` macro.
//!
//! `html!` parses a small JSX-like grammar over `TokenTree`s:
//!
//! - Elements: `<div class="x" id={id}>children</div>`, self-closing
//!   `<br />`, void elements without a close tag (`<input ...>`).
//! - Text: bare words between tags (trimmed). For punctuation-heavy
//!   text prefer an expression child: `<p>{ "Hello!" }</p>`.
//! - Expressions: `{ expr }` as a child or attribute value.
//! - Components: uppercase tags expand to a props-struct call.
//!   `<Badge label="new" />` becomes
//!   a `BadgeProps::default()` with each attribute assigned onto it
//!   (props structs must implement `Default` with public fields).
//!   Every component takes one `*Props` struct with a `children`
//!   field of type `Element`.
//! - Bare attributes (`<input disabled />`) are boolean attributes
//!   on elements and `true` on component props.

use proc_macro::TokenStream;
use proc_macro2::{Delimiter, Ident, Literal, Span, TokenStream as TokenStream2, TokenTree};
use quote::{ToTokens, quote};

const VOID_ELEMENTS: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track",
    "wbr",
];

#[derive(Debug)]
enum AttrValue {
    Bool,
    Lit(Literal),
    Expr(TokenStream2),
}

#[derive(Debug)]
struct Attr {
    name: String,
    value: AttrValue,
}

#[derive(Debug)]
enum Node {
    Element {
        tag: String,
        attrs: Vec<Attr>,
        children: Vec<Node>,
    },
    Component {
        name: Ident,
        attrs: Vec<Attr>,
        children: Vec<Node>,
    },
    Text(String),
    Expr(TokenStream2),
}

struct Parser {
    toks: Vec<TokenTree>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<&TokenTree> {
        self.toks.get(self.pos)
    }

    fn peek_at(&self, n: usize) -> Option<&TokenTree> {
        self.toks.get(self.pos + n)
    }

    fn bump(&mut self) -> Option<TokenTree> {
        let t = self.toks.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }

    fn is_punct(&self, ch: char) -> bool {
        matches!(self.peek(), Some(TokenTree::Punct(p)) if p.as_char() == ch)
    }

    fn is_punct_at(&self, n: usize, ch: char) -> bool {
        matches!(self.peek_at(n), Some(TokenTree::Punct(p)) if p.as_char() == ch)
    }

    fn eat_punct(&mut self, ch: char) -> bool {
        if self.is_punct(ch) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expect_punct(&mut self, ch: char, ctx: &str) -> Result<(), String> {
        if self.eat_punct(ch) {
            Ok(())
        } else {
            Err(format!("expected '{ch}' {ctx}"))
        }
    }

    fn parse_name(&mut self, ctx: &str) -> Result<(String, Ident), String> {
        let first = match self.bump() {
            Some(TokenTree::Ident(id)) => id,
            other => {
                return Err(format!(
                    "expected a name {ctx}, found {}",
                    describe(other.as_ref())
                ));
            }
        };
        let mut name = first.to_string();
        let span = first.span();
        while self.is_punct('-') && matches!(self.peek_at(1), Some(TokenTree::Ident(_))) {
            self.bump(); // '-'
            if let Some(TokenTree::Ident(id)) = self.bump() {
                name.push('-');
                name.push_str(&id.to_string());
            }
        }
        Ok((name, Ident::new(&first.to_string(), span)))
    }

    fn parse_nodes(&mut self, end_tag: Option<&str>) -> Result<Vec<Node>, String> {
        let mut nodes = Vec::new();
        loop {
            if self.pos >= self.toks.len() {
                return match end_tag {
                    Some(tag) => Err(format!(
                        "unclosed element <{tag}>: expected </{tag}> before end of html!"
                    )),
                    None => Ok(nodes),
                };
            }
            if self.is_punct('<') && self.is_punct_at(1, '/') {
                let Some(tag) = end_tag else {
                    return Err("unexpected closing tag at top level of html!".to_string());
                };
                self.bump(); // <
                self.bump(); // /
                let (name, _) = self.parse_name("for the closing tag")?;
                self.expect_punct('>', "to close the closing tag")?;
                if name != tag {
                    return Err(format!(
                        "mismatched closing tag: expected </{tag}>, found </{name}>"
                    ));
                }
                return Ok(nodes);
            }
            if self.is_punct('<') {
                nodes.push(self.parse_element()?);
                continue;
            }
            if matches!(self.peek(), Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Brace)
            {
                if let Some(TokenTree::Group(g)) = self.bump() {
                    nodes.push(Node::Expr(g.stream()));
                }
                continue;
            }
            // Text run until '<' or '{'.
            let mut text = String::new();
            while self.pos < self.toks.len()
                && !self.is_punct('<')
                && !matches!(self.peek(), Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Brace)
            {
                let tt = self.bump().unwrap();
                match &tt {
                    TokenTree::Ident(id) => {
                        if !text.is_empty() && !text.ends_with(' ') && !text.ends_with('(') {
                            text.push(' ');
                        }
                        text.push_str(&id.to_string());
                    }
                    TokenTree::Literal(lit) => {
                        let s = lit.to_string();
                        if s.starts_with('"') {
                            if !text.is_empty() && !text.ends_with(' ') {
                                text.push(' ');
                            }
                            text.push_str(&unescape(&s));
                        } else {
                            if !text.is_empty() && !text.ends_with(' ') {
                                text.push(' ');
                            }
                            text.push_str(&s);
                        }
                    }
                    TokenTree::Punct(p) => {
                        text.push(p.as_char());
                    }
                    TokenTree::Group(g) => {
                        if !text.is_empty() && !text.ends_with(' ') {
                            text.push(' ');
                        }
                        text.push_str(&g.stream().to_string());
                    }
                }
            }
            let text = collapse_spaces(&text);
            if !text.is_empty() {
                nodes.push(Node::Text(text));
            }
        }
    }

    fn parse_element(&mut self) -> Result<Node, String> {
        self.bump(); // '<'
        let (name, name_ident) = self.parse_name("for the tag")?;

        let mut attrs = Vec::new();
        let self_closing;
        loop {
            if self.pos >= self.toks.len() {
                return Err(format!(
                    "unclosed tag <{name}>: expected '>' before end of html!"
                ));
            }
            if self.eat_punct('>') {
                self_closing = false;
                break;
            }
            if self.eat_punct('/') {
                self.expect_punct('>', "after '/' in a self-closing tag")?;
                self_closing = true;
                break;
            }
            let (attr_name, _) = self.parse_name("for an attribute")?;
            let value = if self.eat_punct('=') {
                self.parse_attr_value(&name, &attr_name)?
            } else {
                AttrValue::Bool
            };
            attrs.push(Attr {
                name: attr_name,
                value,
            });
        }

        let is_component = name.chars().next().is_some_and(|c| c.is_ascii_uppercase());
        let is_void = !is_component && VOID_ELEMENTS.contains(&name.as_str());

        let children = if self_closing || is_void {
            Vec::new()
        } else {
            self.parse_nodes(Some(&name))?
        };

        if is_component {
            Ok(Node::Component {
                name: name_ident,
                attrs,
                children,
            })
        } else {
            Ok(Node::Element {
                tag: name,
                attrs,
                children,
            })
        }
    }

    fn parse_attr_value(&mut self, tag: &str, attr: &str) -> Result<AttrValue, String> {
        match self.peek().cloned() {
            Some(TokenTree::Literal(lit)) => {
                self.bump();
                Ok(AttrValue::Lit(lit))
            }
            Some(TokenTree::Group(g)) if g.delimiter() == Delimiter::Brace => {
                self.bump();
                Ok(AttrValue::Expr(g.stream()))
            }
            Some(TokenTree::Ident(id)) => {
                self.bump();
                Ok(AttrValue::Expr(id.to_token_stream()))
            }
            Some(TokenTree::Punct(p)) if p.as_char() == '-' => {
                self.bump();
                match self.bump() {
                    Some(TokenTree::Literal(lit)) => {
                        let lit2 = lit.clone();
                        Ok(AttrValue::Expr(quote!(-#lit2)))
                    }
                    other => Err(format!(
                        "expected a value after '-' for attribute '{attr}' on <{tag}>, found {}",
                        describe(other.as_ref())
                    )),
                }
            }
            other => Err(format!(
                "expected a value for attribute '{attr}' on <{tag}> (a string, or {{expr}}), found {}",
                describe(other.as_ref())
            )),
        }
    }
}

fn describe(tt: Option<&TokenTree>) -> String {
    match tt {
        None => "end of input".to_string(),
        Some(t) => format!("'{t}'"),
    }
}

fn collapse_spaces(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last_space = true; // trims leading space too
    for c in s.chars() {
        if c.is_whitespace() {
            if !last_space {
                out.push(' ');
                last_space = true;
            }
        } else {
            out.push(c);
            last_space = false;
        }
    }
    out.trim_end().to_string()
}

fn unescape(literal: &str) -> String {
    let inner = literal.trim_start_matches('"').trim_end_matches('"');
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some(other) => out.push(other),
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn attr_value_tokens(value: &AttrValue) -> TokenStream2 {
    match value {
        AttrValue::Bool => quote!(::std::option::Option::<::std::string::String>::None),
        AttrValue::Lit(lit) => {
            quote!(::kakuzu::IntoAttrValue::into_attr_value(#lit))
        }
        AttrValue::Expr(ts) => {
            quote!(::kakuzu::IntoAttrValue::into_attr_value(#ts))
        }
    }
}

fn component_field_value(value: &AttrValue) -> TokenStream2 {
    match value {
        AttrValue::Bool => quote!(::kakuzu::IntoProp::into_prop(true)),
        AttrValue::Lit(lit) => quote!(::kakuzu::IntoProp::into_prop(#lit)),
        AttrValue::Expr(ts) => quote!(::kakuzu::IntoProp::into_prop(#ts)),
    }
}

fn node_tokens(node: &Node) -> TokenStream2 {
    match node {
        Node::Text(s) => quote!(::kakuzu::Element::text(#s)),
        Node::Expr(ts) => quote!(::kakuzu::IntoElement::into_element(#ts)),
        Node::Element {
            tag,
            attrs,
            children,
        } => {
            let attr_tokens: Vec<TokenStream2> = attrs
                .iter()
                .map(|a| {
                    let name = &a.name;
                    let v = attr_value_tokens(&a.value);
                    quote!((#name.to_string(), #v))
                })
                .collect();
            let child_tokens: Vec<TokenStream2> = children.iter().map(node_tokens).collect();
            quote!(::kakuzu::Element::tag(
                #tag,
                ::std::vec![#(#attr_tokens),*],
                ::std::vec![#(#child_tokens),*]
            ))
        }
        Node::Component {
            name,
            attrs,
            children,
        } => {
            let props_ident = Ident::new(&format!("{name}Props"), Span::call_site());
            // Assign fields on a default props value instead of a
            // struct literal with ..Default: when every field is set,
            // clippy::needless_update would fire in user code.
            let assign_tokens: Vec<TokenStream2> = attrs
                .iter()
                .map(|a| {
                    let field = Ident::new(&a.name.replace('-', "_"), Span::call_site());
                    let v = component_field_value(&a.value);
                    quote!(props.#field = #v;)
                })
                .collect();
            let child_tokens: Vec<TokenStream2> = children.iter().map(node_tokens).collect();
            quote!(#name({
                let mut props = #props_ident::default();
                #(#assign_tokens)*
                props.children =
                    ::kakuzu::Element::from_children(::std::vec![#(#child_tokens),*]);
                props
            }))
        }
    }
}

/// Build an `Element` tree from JSX-like markup. See the crate docs.
#[proc_macro]
pub fn html(input: TokenStream) -> TokenStream {
    let stream = TokenStream2::from(input);
    let toks: Vec<TokenTree> = stream.into_iter().collect();
    let mut parser = Parser { toks, pos: 0 };
    match parser.parse_nodes(None) {
        Ok(nodes) => {
            if parser.pos < parser.toks.len() {
                let msg = "unexpected trailing tokens in html!";
                return TokenStream::from(quote!(compile_error!(#msg)));
            }
            let expanded = if nodes.len() == 1 {
                node_tokens(&nodes[0])
            } else {
                let child_tokens: Vec<TokenStream2> = nodes.iter().map(node_tokens).collect();
                quote!(::kakuzu::Element::from_children(
                    ::std::vec![#(#child_tokens),*]
                ))
            };
            TokenStream::from(expanded)
        }
        Err(msg) => TokenStream::from(quote!(compile_error!(#msg))),
    }
}
