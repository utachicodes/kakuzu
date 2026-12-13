use std::sync::Mutex;

use kakuzu::prelude::*;
use serde::Serialize;

struct Guestbook {
    entries: Mutex<Vec<(String, String)>>,
}

#[derive(Serialize)]
struct EntryOut {
    name: String,
    message: String,
}

fn err_for(errors: &[(String, String)], field: &str) -> Option<String> {
    errors
        .iter()
        .find(|(f, _)| f == field)
        .map(|(_, m)| m.clone())
}

fn page(
    entries: &[(String, String)],
    errors: &[(String, String)],
    name_value: &str,
    message_value: &str,
) -> Element {
    let name_error = err_for(errors, "name");
    let message_error = err_for(errors, "message");

    let rows: Vec<Element> = entries
        .iter()
        .map(|(name, message)| {
            html! {
                <Card>
                    <p><strong>{ name.clone() }</strong></p>
                    <p>{ message.clone() }</p>
                </Card>
            }
        })
        .collect();

    html! {
        <Layout title="Kakuzu guestbook" description="A fullstack Kakuzu example">
            <Container>
                <Nav brand="Kakuzu" brand_href="/">
                    <NavLink href="/" label="Guestbook" current_path={Some("/".to_string())} />
                </Nav>
                <h1>{ "Guestbook" }</h1>
                <p>
                    <Badge label="server-rendered" />
                    <span>{ " No JavaScript needed to sign." }</span>
                </p>
                <Card>
                    <h2>{ "Sign the guestbook" }</h2>
                    <form method="post" action="/entries">
                        <Input name="name" label="Your name" value={ name_value.to_string() } error={ name_error } required=true />
                        <Textarea name="message" label="Message" value={ message_value.to_string() } error={ message_error } required=true rows={Some(3)} />
                        <Button label="Sign" submit=true />
                    </form>
                </Card>
                { rows }
            </Container>
        </Layout>
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let mut app = App::new().with_state(Guestbook {
        entries: Mutex::new(vec![(
            "ada".to_string(),
            "First entry, from the server.".to_string(),
        )]),
    });

    app.middleware(logger());

    app.get("/assets/kakuzu.css", |c: Context| async move {
        c.bytes(default_stylesheet(), "text/css; charset=utf-8")
    });

    app.get("/", |c: Context| async move {
        let state = c.state::<Guestbook>()?;
        let entries = state.entries.lock().unwrap().clone();
        c.html(page(&entries, &[], "", ""))
    });

    app.post("/entries", |c: Context| async move {
        let state = c.state::<Guestbook>()?;
        let name = c.form_str("name").unwrap_or("").to_string();
        let message = c.form_str("message").unwrap_or("").to_string();

        let mut errors: Vec<(String, String)> = Vec::new();
        if name.trim().is_empty() {
            errors.push(("name".to_string(), "Name is required".to_string()));
        }
        if message.trim().is_empty() {
            errors.push(("message".to_string(), "Message is required".to_string()));
        }

        if !errors.is_empty() {
            let entries = state.entries.lock().unwrap().clone();
            return c.status(400).html(page(&entries, &errors, &name, &message));
        }

        state.entries.lock().unwrap().push((name, message));
        c.redirect("/")
    });

    app.get("/api/entries", |c: Context| async move {
        let state = c.state::<Guestbook>()?;
        let entries: Vec<EntryOut> = state
            .entries
            .lock()
            .unwrap()
            .iter()
            .map(|(name, message)| EntryOut {
                name: name.clone(),
                message: message.clone(),
            })
            .collect();
        c.json(entries)
    });

    app.listen(3000).await
}
