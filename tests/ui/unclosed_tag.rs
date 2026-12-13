use kakuzu::prelude::*;

fn main() {
    let el = html! { <div><span>hi</div> };
    let _ = el.to_string();
}
