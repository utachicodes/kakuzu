use std::fmt;
use std::fmt::Write as _;

use bytes::Bytes;

/// A rendered UI tree node produced by a component.
///
/// Components are plain functions returning `Element`. The `html!`
/// macro builds them from JSX-like markup:
///
/// ```rust
/// use kakuzu::prelude::*;
///
/// fn badge(label: &str) -> Element {
///     html! { <span class="kk-badge">{ label }</span> }
/// }
///
/// assert_eq!(badge("new").to_string(), r#"<span class="kk-badge">new</span>"#);
/// ```
#[derive(Debug, Clone, Default)]
pub struct Element {
    nodes: Vec<Node>,
}

#[derive(Debug, Clone)]
enum Node {
    Text(String),
    Raw(String),
    Tag {
        name: String,
        attrs: Vec<(String, Option<String>)>,
        children: Vec<Node>,
    },
}

const VOID_ELEMENTS: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track",
    "wbr",
];

impl Element {
    /// An empty element (renders to nothing). Used for optional children.
    pub fn empty() -> Self {
        Self { nodes: Vec::new() }
    }

    /// A text node. Escaped on render.
    pub fn text(value: impl Into<String>) -> Self {
        Self {
            nodes: vec![Node::Text(value.into())],
        }
    }

    /// Raw HTML, inserted unescaped. This is the explicit escape hatch:
    /// only pass markup you fully trust. Never pass user input here.
    pub fn raw(value: impl Into<String>) -> Self {
        Self {
            nodes: vec![Node::Raw(value.into())],
        }
    }

    /// A tag with attributes and children.
    ///
    /// Attribute values of `None` render as bare boolean attributes
    /// (`disabled`). Panics on an invalid tag or attribute name,
    /// which is a programmer error the `html!` macro prevents.
    pub fn tag(
        name: impl Into<String>,
        attrs: Vec<(String, Option<String>)>,
        children: Vec<Element>,
    ) -> Self {
        let name = name.into();
        validate_tag_name(&name);
        for (attr, _) in &attrs {
            validate_attr_name(attr);
        }
        let mut child_nodes = Vec::new();
        for child in children {
            child_nodes.extend(child.nodes);
        }
        Self {
            nodes: vec![Node::Tag {
                name,
                attrs,
                children: child_nodes,
            }],
        }
    }

    /// A fragment: renders its children with no wrapper tag.
    pub fn from_children(children: Vec<Element>) -> Self {
        let mut nodes = Vec::new();
        for child in children {
            nodes.extend(child.nodes);
        }
        Self { nodes }
    }

    /// Render to an HTML string.
    pub fn render(&self) -> String {
        self.to_string()
    }

    fn write_nodes(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for node in &self.nodes {
            write_node(node, f)?;
        }
        Ok(())
    }
}

impl fmt::Display for Element {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write_nodes(f)
    }
}

fn write_node(node: &Node, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match node {
        Node::Text(t) => escape_text(t, f),
        Node::Raw(r) => f.write_str(r),
        Node::Tag {
            name,
            attrs,
            children,
        } => {
            f.write_str("<")?;
            f.write_str(name)?;
            for (attr, value) in attrs {
                f.write_str(" ")?;
                f.write_str(attr)?;
                if let Some(v) = value {
                    f.write_str("=\"")?;
                    escape_attr(v, f)?;
                    f.write_str("\"")?;
                }
            }
            f.write_str(">")?;
            if VOID_ELEMENTS.contains(&name.as_str()) {
                return Ok(());
            }
            for child in children {
                write_node(child, f)?;
            }
            f.write_str("</")?;
            f.write_str(name)?;
            f.write_str(">")
        }
    }
}

fn escape_text(text: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    for c in text.chars() {
        match c {
            '&' => f.write_str("&amp;")?,
            '<' => f.write_str("&lt;")?,
            '>' => f.write_str("&gt;")?,
            _ => f.write_char(c)?,
        }
    }
    Ok(())
}

fn escape_attr(text: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    for c in text.chars() {
        match c {
            '&' => f.write_str("&amp;")?,
            '<' => f.write_str("&lt;")?,
            '>' => f.write_str("&gt;")?,
            '"' => f.write_str("&quot;")?,
            '\'' => f.write_str("&#39;")?,
            _ => f.write_char(c)?,
        }
    }
    Ok(())
}

fn validate_tag_name(name: &str) {
    let mut chars = name.chars();
    let valid = match chars.next() {
        Some(c) => {
            (c.is_ascii_alphabetic())
                && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':' | '.'))
        }
        None => false,
    };
    assert!(valid, "invalid HTML element name '{name}'");
}

fn validate_attr_name(name: &str) {
    let mut chars = name.chars();
    let valid = match chars.next() {
        Some(c) => {
            (c.is_ascii_alphabetic() || c == '_')
                && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':' | '.'))
        }
        None => false,
    };
    assert!(valid, "invalid HTML attribute name '{name}'");
}

/// Types that can appear as a child in `html!`.
pub trait IntoElement {
    fn into_element(self) -> Element;
}

impl IntoElement for Element {
    fn into_element(self) -> Element {
        self
    }
}

impl IntoElement for String {
    fn into_element(self) -> Element {
        Element::text(self)
    }
}

impl IntoElement for &str {
    fn into_element(self) -> Element {
        Element::text(self)
    }
}

impl IntoElement for &String {
    fn into_element(self) -> Element {
        Element::text(self.clone())
    }
}

impl IntoElement for Option<Element> {
    fn into_element(self) -> Element {
        self.unwrap_or_else(Element::empty)
    }
}

impl<T: IntoElement> IntoElement for Vec<T> {
    fn into_element(self) -> Element {
        Element::from_children(self.into_iter().map(IntoElement::into_element).collect())
    }
}

macro_rules! impl_into_element_num {
    ($($t:ty),*) => {
        $(
            impl IntoElement for $t {
                fn into_element(self) -> Element {
                    Element::text(self.to_string())
                }
            }
        )*
    };
}
impl_into_element_num!(
    u8, u16, u32, u64, usize, i8, i16, i32, i64, isize, f32, f64, bool
);

/// Types that can appear as an attribute value in `html!`.
/// `None` renders no attribute value (the attribute is omitted only
/// for `Option::None` at the macro level via the builder helpers;
/// a bare attribute in markup has no value at all).
pub trait IntoAttrValue {
    fn into_attr_value(self) -> Option<String>;
}

impl IntoAttrValue for String {
    fn into_attr_value(self) -> Option<String> {
        Some(self)
    }
}

impl IntoAttrValue for &str {
    fn into_attr_value(self) -> Option<String> {
        Some(self.to_string())
    }
}

impl IntoAttrValue for &String {
    fn into_attr_value(self) -> Option<String> {
        Some(self.clone())
    }
}

impl IntoAttrValue for bool {
    fn into_attr_value(self) -> Option<String> {
        Some(self.to_string())
    }
}

impl<T: IntoAttrValue> IntoAttrValue for Option<T> {
    fn into_attr_value(self) -> Option<String> {
        self.and_then(IntoAttrValue::into_attr_value)
    }
}

macro_rules! impl_into_attr_num {
    ($($t:ty),*) => {
        $(
            impl IntoAttrValue for $t {
                fn into_attr_value(self) -> Option<String> {
                    Some(self.to_string())
                }
            }
        )*
    };
}
impl_into_attr_num!(u8, u16, u32, u64, usize, i8, i16, i32, i64, isize, f32, f64);

/// Conversion used by `html!` for component prop values.
///
/// Identity for matching types, plus the two conversions JSX users
/// expect: `&str` into `String`, and `&str`/`String` into
/// `Option<String>`, so `label="Name"` and `label={maybe_name}` both
/// work for an `Option<String>` prop.
pub trait IntoProp<T> {
    fn into_prop(self) -> T;
}

impl<T> IntoProp<T> for T {
    fn into_prop(self) -> T {
        self
    }
}

impl IntoProp<String> for &str {
    fn into_prop(self) -> String {
        self.to_string()
    }
}

impl IntoProp<Option<String>> for &str {
    fn into_prop(self) -> Option<String> {
        Some(self.to_string())
    }
}

impl IntoProp<Option<String>> for String {
    fn into_prop(self) -> Option<String> {
        Some(self)
    }
}

/// Types accepted by `Context::html` / `Response::html`:
/// `Element`, `String`, `&str`, `&String`.
pub trait IntoHtml {
    fn into_html(self) -> String;

    /// Render directly to bytes, avoiding an intermediate `String`
    /// where the type allows it. The default goes through
    /// [`into_html`](IntoHtml::into_html); `&str`/`&String` copy
    /// straight into the `Bytes` allocation (one copy), and `String`
    /// moves its allocation. For a `'static` literal with no copy at
    /// all, use `html_static` instead.
    fn into_html_bytes(self) -> Bytes
    where
        Self: Sized,
    {
        Bytes::from(self.into_html())
    }
}

impl IntoHtml for Element {
    fn into_html(self) -> String {
        self.render()
    }

    fn into_html_bytes(self) -> Bytes {
        Bytes::from(self.render())
    }
}

impl IntoHtml for &Element {
    fn into_html(self) -> String {
        self.render()
    }

    fn into_html_bytes(self) -> Bytes {
        Bytes::from(self.render())
    }
}

impl IntoHtml for String {
    fn into_html(self) -> String {
        self
    }

    fn into_html_bytes(self) -> Bytes {
        Bytes::from(self)
    }
}

impl IntoHtml for &str {
    fn into_html(self) -> String {
        self.to_string()
    }

    fn into_html_bytes(self) -> Bytes {
        Bytes::copy_from_slice(self.as_bytes())
    }
}

impl IntoHtml for &String {
    fn into_html(self) -> String {
        self.clone()
    }

    fn into_html_bytes(self) -> Bytes {
        Bytes::copy_from_slice(self.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_text_and_attrs() {
        let el = Element::tag(
            "div",
            vec![("title".to_string(), Some(r#"a"b<c>&'"#.to_string()))],
            vec![Element::text("<script>alert(1)</script>")],
        );
        let out = el.to_string();
        assert!(out.contains("&lt;script&gt;"), "{out}");
        assert!(out.contains("&quot;"), "{out}");
        assert!(!out.contains("<script>"), "{out}");
    }

    #[test]
    fn void_and_bool_attr() {
        let el = Element::tag(
            "input",
            vec![
                ("type".into(), Some("text".into())),
                ("disabled".into(), None),
            ],
            vec![],
        );
        assert_eq!(el.to_string(), r#"<input type="text" disabled>"#);
    }

    #[test]
    fn raw_passthrough() {
        assert_eq!(Element::raw("<br>").to_string(), "<br>");
    }
}
