//! The pages: written by a tool, changed one block at a time, and looked at through a link that
//! asks for no cookie.

use super::*;

/// A running server, a tab and the page Nina made in it.
pub(super) struct Made {
    pub(super) running: Running,
    pub(super) tab: Tab,
    nina: String,
    id: String,
}

impl Made {
    pub(super) async fn over(running: Running) -> Result<Self> {
        let mut tab = running.tab().await?;
        let nina = tab.new_agent("Nina").await?;
        let blocks = json!([
            {"kind": "checklist", "items": [{"text": "leite"}]},
            {"kind": "button", "label": "Atualizar", "does": "procura", "ask": "procure"},
        ]);
        let mut made = Self {
            running,
            tab,
            nina,
            id: String::new(),
        };
        made.says("page_make", &json!({"title": "Compras", "blocks": blocks}))
            .await?;
        let pages = made
            .tab
            .reply_to(json!({"type": "livePages"}), "livePages")
            .await?;
        made.id = pages[0]["id"].as_str().context("no page")?.to_owned();
        Ok(made)
    }

    pub(super) fn id(&self) -> &str {
        &self.id
    }

    /// Has the fake tool use one of the tools of the server, and waits for the answer.
    async fn says(&mut self, tool: &str, input: &Value) -> Result<()> {
        let id = new_id();
        let command = create(&id, &self.nina, &format!("tool {tool} {input}"));
        let mut view = View::default();
        self.tab.converse(&id, &mut view, command, 2).await
    }

    pub(super) async fn page(&mut self) -> Result<Value> {
        let command = json!({"type": "livePage", "id": self.id});
        self.tab.reply_to(command, "livePage").await
    }

    /// The path of a new link, or nothing when the one there is goes on.
    pub(super) async fn link(&mut self, password: Option<&str>) -> Result<Value> {
        let mut command = json!({"type": "linkPage", "id": self.id, "days": 7});
        if let Some(password) = password {
            command["password"] = password.into();
        }
        self.tab.reply_to(command, "link").await
    }

    /// What the screen of a link posts, with no cookie nor origin.
    async fn visit(&self, path: &str, password: Option<&str>) -> Result<Answer> {
        let body = json!({"password": password}).to_string();
        self.running.request("POST", path, &[], &body).await
    }
}

/// The address of [`Running::public`].
const PUBLIC: &str = "https://anarchy.example";

/// The path of `link`, which has to be of the address `outside`.
pub(super) fn path_of(link: &Value, outside: &str) -> Result<String> {
    let link = link.as_str().context("no link")?;
    let path = link.strip_prefix(outside);
    Ok(path
        .with_context(|| format!("{link} is not of {outside}"))?
        .to_owned())
}

#[tokio::test]
async fn one_block_is_changed_and_the_version_before_brought_back() -> Result<()> {
    let mut made = Made::over(Running::start().await?).await?;
    let to = json!({"kind": "text", "text": "tudo comprado"});

    made.says("page_change", &json!({"id": made.id, "block": 1, "to": to}))
        .await?;

    let page = made.page().await?;
    assert_eq!(page["version"], 2);
    assert_eq!(page["blocks"][0]["body"]["text"], "tudo comprado");
    assert_eq!(page["blocks"][1]["body"]["kind"], "button");
    assert_eq!(page["linkable"], false);
    made.tab
        .done(json!({"type": "restorePage", "id": made.id}))
        .await?;
    assert_eq!(made.page().await?["blocks"][0]["body"]["kind"], "checklist");
    made.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_program_on_this_machine_alone_makes_no_link() -> Result<()> {
    let mut made = Made::over(Running::start().await?).await?;
    let command = json!({"type": "linkPage", "id": made.id, "days": 7});

    let why = made.tab.refused(command).await?;

    assert!(why.contains("only on this machine"), "{why}");
    let answer = made.visit("/p/anything", None).await?;
    assert_eq!(answer.status, 404);
    made.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_link_shows_a_copy_until_it_is_turned_off() -> Result<()> {
    let mut made = Made::over(Running::public().await?).await?;
    let path = path_of(&made.link(None).await?, PUBLIC)?;

    let answer = made.visit(&path, None).await?;

    assert_eq!(answer.status, 200);
    assert!(answer.body.contains("leite"), "{}", answer.body);
    for hidden in ["button", "procure", "Nina", made.id.as_str()] {
        assert!(!answer.body.contains(hidden), "{}", answer.body);
    }
    for rule in [
        "default-src 'none'",
        "noindex",
        "referrer-policy: no-referrer",
        "cache-control: no-store",
    ] {
        assert!(answer.head.contains(rule), "{}", answer.head);
    }
    assert!(!answer.head.contains("set-cookie"), "{}", answer.head);
    assert_eq!(made.visit("/p/another", None).await?.status, 404);

    made.tab
        .done(json!({"type": "unlinkPage", "id": made.id}))
        .await?;
    assert_eq!(made.visit(&path, None).await?.status, 404);
    made.running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn wrong_passwords_of_a_link_are_made_to_wait() -> Result<()> {
    let mut made = Made::over(Running::public().await?).await?;
    let path = path_of(&made.link(Some("certa")).await?, PUBLIC)?;

    assert_eq!(made.visit(&path, None).await?.status, 401);
    let mut statuses = Vec::new();
    for _ in 0..8 {
        statuses.push(made.visit(&path, Some("errada")).await?.status);
    }

    assert_eq!(statuses[0], 403, "{statuses:?}");
    assert_eq!(statuses.last(), Some(&429), "{statuses:?}");
    // While it waits, not even the right one is looked at.
    assert_eq!(made.visit(&path, Some("certa")).await?.status, 429);
    made.running.server.shutdown().await;
    Ok(())
}
