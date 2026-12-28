#![allow(non_snake_case)]
//! Built-in UI components.
//!
//! Each component is a function taking a `*Props` struct, so `html!`
//! can write `<Button label="Save" />` and expand it to
//! `Button(ButtonProps { label: "Save".into(), children: ... })`.
//! All markup is semantic HTML: labels associated with inputs,
//! native `<dialog>`, focus-visible styles from the default
//! stylesheet. Interactivity beyond native elements arrives with
//! client islands in Phase 5.

use crate::element::Element;

fn attr(name: &str, value: impl Into<String>) -> (String, Option<String>) {
    (name.to_string(), Some(value.into()))
}

fn bool_attr(name: &str, on: bool) -> Option<(String, Option<String>)> {
    on.then(|| (name.to_string(), None))
}

fn classes(base: &str, extra: Option<&str>) -> String {
    match extra {
        Some(e) if !e.is_empty() => format!("{base} {e}"),
        _ => base.to_string(),
    }
}

// ---------- Layout ----------

/// Props for [`Layout`].
#[derive(Debug, Clone)]
pub struct LayoutProps {
    pub title: String,
    pub description: Option<String>,
    /// Stylesheet URL. Defaults to `/assets/kakuzu.css`.
    pub stylesheet: Option<String>,
    pub children: Element,
}

impl Default for LayoutProps {
    fn default() -> Self {
        Self {
            title: String::new(),
            description: None,
            stylesheet: None,
            children: Element::empty(),
        }
    }
}

/// The document shell: doctype, head, metadata, stylesheet, body.
///
/// ```rust
/// use kakuzu::prelude::*;
/// # fn page() -> Element {
/// html! { <Layout title="Home"><h1>{"Hi"}</h1></Layout> }
/// # }
/// ```
pub fn Layout(props: LayoutProps) -> Element {
    let stylesheet = props
        .stylesheet
        .unwrap_or_else(|| "/assets/kakuzu.css".to_string());
    let mut head_children = vec![
        Element::tag("meta", vec![attr("charset", "utf-8")], vec![]),
        Element::tag(
            "meta",
            vec![
                attr("name", "viewport"),
                attr("content", "width=device-width, initial-scale=1"),
            ],
            vec![],
        ),
        Element::tag("title", vec![], vec![Element::text(props.title.clone())]),
    ];
    if let Some(desc) = &props.description {
        head_children.push(Element::tag(
            "meta",
            vec![attr("name", "description"), attr("content", desc.clone())],
            vec![],
        ));
    }
    head_children.push(Element::tag(
        "link",
        vec![attr("rel", "stylesheet"), attr("href", stylesheet)],
        vec![],
    ));
    Element::from_children(vec![
        Element::raw("<!DOCTYPE html>\n"),
        Element::tag(
            "html",
            vec![attr("lang", "en")],
            vec![
                Element::tag("head", vec![], head_children),
                Element::tag("body", vec![], vec![props.children]),
            ],
        ),
    ])
}

// ---------- Button ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonKind {
    #[default]
    Primary,
    Secondary,
    Danger,
    Ghost,
}

impl ButtonKind {
    fn class(&self) -> &'static str {
        match self {
            ButtonKind::Primary => "kk-btn kk-btn-primary",
            ButtonKind::Secondary => "kk-btn kk-btn-secondary",
            ButtonKind::Danger => "kk-btn kk-btn-danger",
            ButtonKind::Ghost => "kk-btn kk-btn-ghost",
        }
    }
}

/// Props for [`Button`].
#[derive(Debug, Clone, Default)]
pub struct ButtonProps {
    pub label: String,
    #[allow(dead_code)]
    pub children: Element,
    pub kind: ButtonKind,
    /// Render as a link with this href instead of a `<button>`.
    pub href: Option<String>,
    /// `type="submit"` (for forms). Default is `type="button"`.
    pub submit: bool,
    pub name: Option<String>,
    pub value: Option<String>,
    pub class_name: Option<String>,
}

/// A button, or a link styled as a button when `href` is set.
pub fn Button(props: ButtonProps) -> Element {
    let class = classes(props.kind.class(), props.class_name.as_deref());
    let label = if props.label.is_empty() {
        props.children.clone()
    } else {
        Element::text(props.label.clone())
    };
    if let Some(href) = props.href {
        return Element::tag(
            "a",
            vec![attr("class", class), attr("href", href)],
            vec![label],
        );
    }
    let mut attrs = vec![
        attr("class", class),
        attr("type", if props.submit { "submit" } else { "button" }),
    ];
    if let Some(name) = &props.name {
        attrs.push(attr("name", name.clone()));
    }
    if let Some(value) = &props.value {
        attrs.push(attr("value", value.clone()));
    }
    Element::tag("button", attrs, vec![label])
}

// ---------- Form fields ----------

fn field_id(name: &str) -> String {
    format!("kk-field-{name}")
}

fn field_shell(name: &str, label: Option<&str>, error: Option<&str>, control: Element) -> Element {
    let mut children = Vec::new();
    if let Some(label) = label {
        children.push(Element::tag(
            "label",
            vec![attr("class", "kk-label"), attr("for", field_id(name))],
            vec![Element::text(label)],
        ));
    }
    children.push(control);
    if let Some(err) = error {
        children.push(Element::tag(
            "p",
            vec![
                attr("class", "kk-field-error"),
                attr("id", format!("{}-error", field_id(name))),
            ],
            vec![Element::text(err)],
        ));
    }
    Element::tag("div", vec![attr("class", "kk-field")], children)
}

fn described_by(name: &str, error: Option<&str>) -> Vec<(String, Option<String>)> {
    match error {
        Some(_) => vec![
            attr("aria-invalid", "true"),
            attr("aria-describedby", format!("{}-error", field_id(name))),
        ],
        None => vec![],
    }
}

/// Props for [`Input`].
#[derive(Debug, Clone, Default)]
pub struct InputProps {
    pub name: String,
    pub label: Option<String>,
    pub value: Option<String>,
    pub placeholder: Option<String>,
    /// Input type, default `text`.
    pub input_type: Option<String>,
    pub required: bool,
    pub error: Option<String>,
    pub class_name: Option<String>,
    #[allow(dead_code)]
    pub children: Element,
}

/// A labeled text-like input with an associated `<label for>` and
/// error text wired via `aria-describedby` when `error` is set.
pub fn Input(props: InputProps) -> Element {
    let mut attrs = vec![
        attr("class", classes("kk-input", props.class_name.as_deref())),
        attr("id", field_id(&props.name)),
        attr("name", props.name.clone()),
        attr(
            "type",
            props.input_type.unwrap_or_else(|| "text".to_string()),
        ),
    ];
    if let Some(v) = &props.value {
        attrs.push(attr("value", v.clone()));
    }
    if let Some(p) = &props.placeholder {
        attrs.push(attr("placeholder", p.clone()));
    }
    if let Some(b) = bool_attr("required", props.required) {
        attrs.push(b);
    }
    attrs.extend(described_by(&props.name, props.error.as_deref()));
    let control = Element::tag("input", attrs, vec![]);
    field_shell(
        &props.name,
        props.label.as_deref(),
        props.error.as_deref(),
        control,
    )
}

/// Props for [`Textarea`].
#[derive(Debug, Clone, Default)]
pub struct TextareaProps {
    pub name: String,
    pub label: Option<String>,
    pub value: Option<String>,
    pub placeholder: Option<String>,
    pub rows: Option<u32>,
    pub required: bool,
    pub error: Option<String>,
    #[allow(dead_code)]
    pub children: Element,
}

/// A labeled `<textarea>`.
pub fn Textarea(props: TextareaProps) -> Element {
    let mut attrs = vec![
        attr("class", "kk-input"),
        attr("id", field_id(&props.name)),
        attr("name", props.name.clone()),
    ];
    if let Some(rows) = props.rows {
        attrs.push(attr("rows", rows.to_string()));
    }
    if let Some(p) = &props.placeholder {
        attrs.push(attr("placeholder", p.clone()));
    }
    if let Some(b) = bool_attr("required", props.required) {
        attrs.push(b);
    }
    attrs.extend(described_by(&props.name, props.error.as_deref()));
    let control = Element::tag(
        "textarea",
        attrs,
        vec![Element::text(props.value.unwrap_or_default())],
    );
    field_shell(
        &props.name,
        props.label.as_deref(),
        props.error.as_deref(),
        control,
    )
}

/// Props for [`Select`].
#[derive(Debug, Clone, Default)]
pub struct SelectProps {
    pub name: String,
    pub label: Option<String>,
    /// (value, label) pairs.
    pub options: Vec<(String, String)>,
    pub selected: Option<String>,
    pub error: Option<String>,
    pub required: bool,
    #[allow(dead_code)]
    pub children: Element,
}

/// A labeled `<select>` with the selected option marked.
pub fn Select(props: SelectProps) -> Element {
    let mut attrs = vec![
        attr("class", "kk-input"),
        attr("id", field_id(&props.name)),
        attr("name", props.name.clone()),
    ];
    if let Some(b) = bool_attr("required", props.required) {
        attrs.push(b);
    }
    attrs.extend(described_by(&props.name, props.error.as_deref()));
    let options = props
        .options
        .iter()
        .map(|(value, label)| {
            let mut oattrs = vec![attr("value", value.clone())];
            if props.selected.as_deref() == Some(value.as_str()) {
                oattrs.push(bool_attr("selected", true).unwrap());
            }
            Element::tag("option", oattrs, vec![Element::text(label.clone())])
        })
        .collect();
    let control = Element::tag("select", attrs, options);
    field_shell(
        &props.name,
        props.label.as_deref(),
        props.error.as_deref(),
        control,
    )
}

/// Props for [`Checkbox`].
#[derive(Debug, Clone, Default)]
pub struct CheckboxProps {
    pub name: String,
    pub label: Option<String>,
    pub checked: bool,
    pub value: Option<String>,
    #[allow(dead_code)]
    pub children: Element,
}

/// A checkbox with its label beside it.
pub fn Checkbox(props: CheckboxProps) -> Element {
    let mut attrs = vec![
        attr("class", "kk-check"),
        attr("id", field_id(&props.name)),
        attr("name", props.name.clone()),
        attr("type", "checkbox"),
    ];
    if let Some(v) = &props.value {
        attrs.push(attr("value", v.clone()));
    }
    if let Some(b) = bool_attr("checked", props.checked) {
        attrs.push(b);
    }
    let input = Element::tag("input", attrs, vec![]);
    let mut children = vec![input];
    if let Some(label) = &props.label {
        children.push(Element::tag(
            "label",
            vec![
                attr("class", "kk-label kk-label-inline"),
                attr("for", field_id(&props.name)),
            ],
            vec![Element::text(label.clone())],
        ));
    }
    Element::tag("div", vec![attr("class", "kk-field")], children)
}

/// Props for [`Radio`].
#[derive(Debug, Clone, Default)]
pub struct RadioProps {
    pub name: String,
    pub label: Option<String>,
    pub value: String,
    pub checked: bool,
    #[allow(dead_code)]
    pub children: Element,
}

/// One radio option (share `name` across a group).
pub fn Radio(props: RadioProps) -> Element {
    let id = format!("{}-{}", field_id(&props.name), props.value);
    let mut attrs = vec![
        attr("class", "kk-check"),
        attr("id", id.clone()),
        attr("name", props.name.clone()),
        attr("type", "radio"),
        attr("value", props.value.clone()),
    ];
    if let Some(b) = bool_attr("checked", props.checked) {
        attrs.push(b);
    }
    let input = Element::tag("input", attrs, vec![]);
    let mut children = vec![input];
    if let Some(label) = &props.label {
        children.push(Element::tag(
            "label",
            vec![attr("class", "kk-label kk-label-inline"), attr("for", id)],
            vec![Element::text(label.clone())],
        ));
    }
    Element::tag("div", vec![attr("class", "kk-field")], children)
}

// ---------- Display ----------

/// Props for [`Card`].
#[derive(Debug, Clone, Default)]
pub struct CardProps {
    pub children: Element,
    pub class_name: Option<String>,
}

/// A bordered content card.
pub fn Card(props: CardProps) -> Element {
    Element::tag(
        "div",
        vec![attr(
            "class",
            classes("kk-card", props.class_name.as_deref()),
        )],
        vec![props.children],
    )
}

/// Props for [`Badge`].
#[derive(Debug, Clone, Default)]
pub struct BadgeProps {
    pub label: String,
    /// Variant class suffix: "", "success", "warning", "danger", "info".
    pub variant: Option<String>,
    #[allow(dead_code)]
    pub children: Element,
}

/// A small pill label.
pub fn Badge(props: BadgeProps) -> Element {
    let class = match &props.variant {
        Some(v) if !v.is_empty() => format!("kk-badge kk-badge-{v}"),
        _ => "kk-badge".to_string(),
    };
    let content = if props.label.is_empty() {
        props.children
    } else {
        Element::text(props.label)
    };
    Element::tag("span", vec![attr("class", class)], vec![content])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AlertKind {
    #[default]
    Info,
    Success,
    Warning,
    Error,
}

/// Props for [`Alert`].
#[derive(Debug, Clone, Default)]
pub struct AlertProps {
    pub children: Element,
    pub kind: AlertKind,
    pub title: Option<String>,
}

/// A callout box. `Error` uses `role="alert"`, others `role="status"`.
pub fn Alert(props: AlertProps) -> Element {
    let (class, role) = match props.kind {
        AlertKind::Info => ("kk-alert kk-alert-info", "status"),
        AlertKind::Success => ("kk-alert kk-alert-success", "status"),
        AlertKind::Warning => ("kk-alert kk-alert-warning", "status"),
        AlertKind::Error => ("kk-alert kk-alert-error", "alert"),
    };
    let mut children = Vec::new();
    if let Some(title) = &props.title {
        children.push(Element::tag(
            "p",
            vec![attr("class", "kk-alert-title")],
            vec![Element::text(title.clone())],
        ));
    }
    children.push(props.children);
    Element::tag(
        "div",
        vec![attr("class", class), attr("role", role)],
        children,
    )
}

/// Props for [`Container`].
#[derive(Debug, Clone, Default)]
pub struct ContainerProps {
    pub children: Element,
    pub class_name: Option<String>,
}

/// A centered max-width page container.
pub fn Container(props: ContainerProps) -> Element {
    Element::tag(
        "div",
        vec![attr(
            "class",
            classes("kk-container", props.class_name.as_deref()),
        )],
        vec![props.children],
    )
}

/// Props for [`NavLink`].
#[derive(Debug, Clone, Default)]
pub struct NavLinkProps {
    pub href: String,
    pub label: String,
    /// The current request path, for active styling.
    pub current_path: Option<String>,
    #[allow(dead_code)]
    pub children: Element,
}

/// A nav link, marked `aria-current="page"` when it is the current path.
pub fn NavLink(props: NavLinkProps) -> Element {
    let active = props.current_path.as_deref() == Some(props.href.as_str());
    let mut attrs = vec![
        attr(
            "class",
            if active {
                "kk-nav-link kk-nav-link-active"
            } else {
                "kk-nav-link"
            },
        ),
        attr("href", props.href.clone()),
    ];
    if active {
        attrs.push(attr("aria-current", "page"));
    }
    let label = if props.label.is_empty() {
        props.children
    } else {
        Element::text(props.label)
    };
    Element::tag("a", attrs, vec![label])
}

/// Props for [`Nav`].
#[derive(Debug, Clone, Default)]
pub struct NavProps {
    pub children: Element,
    pub brand: Option<String>,
    pub brand_href: Option<String>,
}

/// Top navigation bar. Brand link first, then children (NavLinks).
pub fn Nav(props: NavProps) -> Element {
    let mut children = Vec::new();
    if let Some(brand) = &props.brand {
        children.push(Element::tag(
            "a",
            vec![
                attr("class", "kk-nav-brand"),
                attr(
                    "href",
                    props.brand_href.clone().unwrap_or_else(|| "/".into()),
                ),
            ],
            vec![Element::text(brand.clone())],
        ));
    }
    children.push(props.children);
    Element::tag("nav", vec![attr("class", "kk-nav")], children)
}

/// Props for [`Table`].
#[derive(Debug, Clone, Default)]
pub struct TableProps {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub caption: Option<String>,
    #[allow(dead_code)]
    pub children: Element,
}

/// A simple data table.
pub fn Table(props: TableProps) -> Element {
    let mut parts = Vec::new();
    if let Some(caption) = &props.caption {
        parts.push(Element::tag(
            "caption",
            vec![],
            vec![Element::text(caption.clone())],
        ));
    }
    if !props.headers.is_empty() {
        let head = Element::tag(
            "thead",
            vec![],
            vec![Element::tag(
                "tr",
                vec![],
                props
                    .headers
                    .iter()
                    .map(|h| {
                        Element::tag(
                            "th",
                            vec![attr("scope", "col")],
                            vec![Element::text(h.clone())],
                        )
                    })
                    .collect(),
            )],
        );
        parts.push(head);
    }
    let body_rows = props
        .rows
        .iter()
        .map(|row| {
            Element::tag(
                "tr",
                vec![],
                row.iter()
                    .map(|cell| Element::tag("td", vec![], vec![Element::text(cell.clone())]))
                    .collect(),
            )
        })
        .collect();
    parts.push(Element::tag("tbody", vec![], body_rows));
    Element::tag("table", vec![attr("class", "kk-table")], parts)
}

/// Props for [`Dialog`].
#[derive(Debug, Clone, Default)]
pub struct DialogProps {
    pub children: Element,
    pub id: Option<String>,
    /// Accessible name (`aria-label`). Set it unless the content has a
    /// heading you label the dialog with yourself.
    pub label: Option<String>,
}

/// A native `<dialog>` wrapper. Open it with the native
/// `showModal()` call or render server-opened; no JS required
/// from Kakuzu.
pub fn Dialog(props: DialogProps) -> Element {
    let mut attrs = vec![attr("class", "kk-dialog")];
    if let Some(id) = &props.id {
        attrs.push(attr("id", id.clone()));
    }
    if let Some(label) = &props.label {
        attrs.push(attr("aria-label", label.clone()));
    }
    Element::tag("dialog", attrs, vec![props.children])
}

// ---------- Islands (Phase 5, JS-first narrow scope) ----------

/// Props for [`Counter`].
#[derive(Debug, Clone, Default)]
pub struct CounterProps {
    pub initial: i64,
    pub label: Option<String>,
    #[allow(dead_code)]
    pub children: Element,
}

/// An interactive counter island. Renders fully on the server (works
/// with JavaScript disabled, buttons inert). Include
/// [`islands_script`](crate::islands_script) on pages that use it
/// and the buttons wire up in the browser. See docs/islands-spike.md.
///
/// Accessibility: the wrapper is a `role="group"` named by `label`
/// (default "Counter"), and the value is a `role="status"` live
/// region, so a screen reader announces each new value politely.
pub fn Counter(props: CounterProps) -> Element {
    // The group's accessible name: the label, or "Counter" without one.
    let group_name = props
        .label
        .clone()
        .filter(|l| !l.trim().is_empty())
        .unwrap_or_else(|| "Counter".to_string());
    let mut children = Vec::new();
    if let Some(label) = &props.label {
        children.push(Element::text(label.clone()));
        children.push(Element::text(" "));
    }
    children.push(Element::tag(
        "button",
        vec![
            attr("type", "button"),
            attr("data-counter-delta", "-1"),
            attr("aria-label", "Decrease"),
        ],
        vec![Element::text("-")],
    ));
    children.push(Element::tag(
        "span",
        // A polite live region: a screen reader announces the new value
        // when the island script updates it.
        vec![attr("data-counter-value", ""), attr("role", "status")],
        vec![Element::text(props.initial.to_string())],
    ));
    children.push(Element::tag(
        "button",
        vec![
            attr("type", "button"),
            attr("data-counter-delta", "1"),
            attr("aria-label", "Increase"),
        ],
        vec![Element::text("+")],
    ));
    Element::tag(
        "div",
        vec![
            attr("class", "kk-counter"),
            attr("role", "group"),
            attr("aria-label", group_name),
            attr("data-kakuzu-island", "counter"),
            attr("data-initial", props.initial.to_string()),
        ],
        children,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_includes_doctype_title_and_css() {
        let out = Layout(LayoutProps {
            title: "Home".into(),
            children: Element::text("body"),
            ..Default::default()
        })
        .to_string();
        assert!(out.starts_with("<!DOCTYPE html>"), "{out}");
        assert!(out.contains("<title>Home</title>"), "{out}");
        assert!(out.contains("/assets/kakuzu.css"), "{out}");
        assert!(out.contains("body"), "{out}");
    }

    #[test]
    fn input_label_association_and_error() {
        let out = Input(InputProps {
            name: "email".into(),
            label: Some("Email".into()),
            error: Some("Required".into()),
            ..Default::default()
        })
        .to_string();
        assert!(out.contains(r#"for="kk-field-email""#), "{out}");
        assert!(out.contains(r#"id="kk-field-email""#), "{out}");
        assert!(out.contains("aria-invalid=\"true\""), "{out}");
        assert!(out.contains("Required"), "{out}");
    }

    #[test]
    fn button_link_variant() {
        let out = Button(ButtonProps {
            label: "Docs".into(),
            href: Some("/docs".into()),
            ..Default::default()
        })
        .to_string();
        assert!(out.starts_with("<a "), "{out}");
        assert!(out.contains(r#"href="/docs""#), "{out}");
    }

    #[test]
    fn navlink_active() {
        let out = NavLink(NavLinkProps {
            href: "/docs".into(),
            label: "Docs".into(),
            current_path: Some("/docs".into()),
            ..Default::default()
        })
        .to_string();
        assert!(out.contains("aria-current=\"page\""), "{out}");
    }

    #[test]
    fn counter_island_markup() {
        let out = Counter(CounterProps {
            initial: 2,
            ..Default::default()
        })
        .to_string();
        assert!(out.contains(r#"data-kakuzu-island="counter""#), "{out}");
        assert!(out.contains(r#"data-initial="2""#), "{out}");
        assert!(out.contains(r#"role="status""#), "{out}");
        assert!(out.contains(r#"role="group""#), "{out}");
        assert!(out.contains(r#"aria-label="Counter""#), "{out}");
        assert!(
            out.contains(r#"<span data-counter-value="" role="status">2</span>"#),
            "{out}"
        );
        // No-JS markup is otherwise unchanged: buttons, class, island hook.
        assert!(out.contains(r#"class="kk-counter""#), "{out}");
        assert!(out.contains(r#"data-counter-delta="-1""#), "{out}");
    }

    #[test]
    fn counter_group_is_named_by_label() {
        let out = Counter(CounterProps {
            label: Some("Seats <2>".into()),
            ..Default::default()
        })
        .to_string();
        assert!(out.contains(r#"aria-label="Seats &lt;2&gt;""#), "{out}");
        let blank = Counter(CounterProps {
            label: Some("  ".into()),
            ..Default::default()
        })
        .to_string();
        assert!(blank.contains(r#"aria-label="Counter""#), "{blank}");
    }

    #[test]
    fn dialog_label_is_optional() {
        let plain = Dialog(DialogProps::default()).to_string();
        assert!(!plain.contains("aria-label"), "{plain}");
        let named = Dialog(DialogProps {
            label: Some("Confirm".into()),
            ..Default::default()
        })
        .to_string();
        assert!(named.contains(r#"aria-label="Confirm""#), "{named}");
    }

    #[test]
    fn select_marks_selected() {
        let out = Select(SelectProps {
            name: "role".into(),
            options: vec![("a".into(), "Admin".into()), ("u".into(), "User".into())],
            selected: Some("u".into()),
            ..Default::default()
        })
        .to_string();
        assert!(out.contains(r#"value="u" selected"#), "{out}");
    }
}
