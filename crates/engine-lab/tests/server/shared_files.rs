//! Files that are shared: between the people of the house, with the bots of a project, and with
//! who has no account, by a link.

use super::{pages::path_of, *};

const PUBLIC: &str = "https://anarchy.example";
const PAGE_LIKE: &str = "<!doctype html><script>alert(document.cookie)</script>";

/// Someone who came in to take part, and keeps to themselves what they send.
struct Member {
    tab: Tab,
    cookie: String,
    id: String,
}

impl Running {
    async fn takes_part(&self, owner: &mut Tab, name: &str) -> Result<Member> {
        let cookie = self.joined(owner, name, "member").await?;
        let (tab, me) = self.greeted(&cookie).await?;
        let id = me["id"].as_str().context("no id")?.to_owned();
        Ok(Member { tab, cookie, id })
    }

    /// Sends a document as whoever has this cookie, and gives its id.
    async fn document(&self, cookie: &str, name: &str, content: &str) -> Result<String> {
        let origin = format!("http://{}", self.host);
        self.document_from(&origin, cookie, name, content).await
    }

    /// The same from a page of `origin`, as of a server reached from the web.
    pub(super) async fn document_from(
        &self,
        origin: &str,
        cookie: &str,
        name: &str,
        content: &str,
    ) -> Result<String> {
        let headers = [("Origin", origin), ("Cookie", cookie)];
        let path = format!("/documents?name={name}");
        let sent = self.request("POST", &path, &headers, content).await?;
        ensure!(sent.status == 201, "refused: {}", sent.status);
        let item: Value = serde_json::from_str(&sent.body)?;
        Ok(item["id"].as_str().context("no id")?.to_owned())
    }

    async fn documented(&self, cookie: &str, id: &str) -> Result<Answer> {
        let path = format!("/documents/{id}");
        self.get(&path, &[("Cookie", cookie)]).await
    }
}

/// A server with its owner and two who take part.
struct House {
    running: Running,
    owner: Tab,
    bia: Member,
    theo: Member,
}

async fn house(running: Running) -> Result<House> {
    let mut owner = running.tab().await?;
    let bia = running.takes_part(&mut owner, "Bia").await?;
    let theo = running.takes_part(&mut owner, "Théo").await?;
    Ok(House {
        running,
        owner,
        bia,
        theo,
    })
}

/// A server reached from outside with one document of its owner.
async fn one_document(name: &str, content: &str) -> Result<(Running, Tab, String)> {
    let running = Running::public().await?;
    let owner = running.tab().await?;
    let id = running.document(&running.cookie, name, content).await?;
    Ok((running, owner, id))
}

async fn listed(tab: &mut Tab) -> Result<Value> {
    tab.reply_to(json!({"type": "files"}), "fileList").await
}

/// The line of a file or of a folder of the list, by its name.
fn named<'a>(list: &'a Value, what: &str, name: &str) -> Option<&'a Value> {
    list[what]
        .as_array()?
        .iter()
        .find(|one| one["name"] == name)
}

async fn folder_of(tab: &mut Tab, name: &str) -> Result<String> {
    let id = new_id();
    let command = json!({"type": "putFileFolder", "id": id, "name": name});
    tab.done(command).await?;
    Ok(id)
}

async fn moved(tab: &mut Tab, file: &str, folder: &str) -> Result<()> {
    let command = json!({"type": "moveFile", "fileId": file, "folderId": folder});
    tab.done(command).await?;
    Ok(())
}

fn access(id: &str, folder: bool, entries: Value) -> Value {
    json!({"type": "setFileAccess", "id": id, "folder": folder, "entries": entries})
}

async fn text_of(tab: &mut Tab, id: &str) -> Result<Value> {
    let command = json!({"type": "fileText", "fileId": id});
    tab.reply_to(command, "textFile").await
}

fn save(id: &str, text: &str, base: &Value) -> Value {
    json!({"type": "saveText", "fileId": id, "text": text, "base": base["version"]})
}

/// Makes or changes the link of a file or a folder, and gives its path.
async fn linked(tab: &mut Tab, id: &str, folder: bool, password: Option<&str>) -> Result<String> {
    let mut command = json!({"type": "linkFile", "id": id, "folder": folder, "days": 7});
    if let Some(password) = password {
        command["password"] = password.into();
    }
    let link = tab.reply_to(command, "fileLink").await?;
    path_of(&link["link"]["link"], PUBLIC)
}

/// What the screen of a link posts, with no cookie nor origin.
async fn visit(running: &Running, path: &str, password: Option<&str>) -> Result<Answer> {
    let body = json!({"password": password}).to_string();
    running.request("POST", path, &[], &body).await
}

/// Where a file of a link that was opened is asked for.
fn download_path(path: &str, opened: &Value, file: &str) -> Result<String> {
    let ticket = opened["ticket"].as_str().context("no ticket")?;
    Ok(format!("{path}/{ticket}/{file}"))
}

fn opened(answer: &Answer) -> Result<Value> {
    ensure!(answer.status == 200, "not opened: {}", answer.status);
    Ok(serde_json::from_str(&answer.body)?)
}

/// A file of a link served as a page would run as one of ours, with the cookie of who opens it.
#[tokio::test]
async fn a_file_of_a_link_is_given_to_keep_and_never_runs() -> Result<()> {
    let (running, mut owner, id) = one_document("carta.html", PAGE_LIKE).await?;
    let path = linked(&mut owner, &id, false, None).await?;

    let answer = visit(&running, &path, None).await?;
    let shown = opened(&answer)?;

    assert_eq!(shown["files"][0]["name"], "carta.html", "{shown}");
    for rule in ["cache-control: no-store", "noindex", "default-src 'none'"] {
        assert!(answer.head.contains(rule), "{}", answer.head);
    }
    assert!(!answer.head.contains("set-cookie"), "{}", answer.head);
    let file = running
        .get(&download_path(&path, &shown, &id)?, &[])
        .await?;
    assert_eq!((file.status, file.body.as_str()), (200, PAGE_LIKE));
    for rule in [
        "content-type: application/octet-stream",
        "content-disposition: attachment",
        "content-security-policy: default-src 'none'; sandbox",
        "x-content-type-options: nosniff",
        "cache-control: no-store",
        "referrer-policy: no-referrer",
    ] {
        assert!(file.head.contains(rule), "{}", file.head);
    }
    assert!(!file.head.contains("set-cookie"), "{}", file.head);
    running.server.shutdown().await;
    Ok(())
}

/// Telling an ended link apart from one that never was says which addresses were once good.
#[tokio::test]
async fn a_link_that_ended_answers_as_one_that_never_was() -> Result<()> {
    let (running, mut owner, id) = one_document("lista.txt", "leite").await?;
    let path = linked(&mut owner, &id, false, None).await?;
    let file = download_path(&path, &opened(&visit(&running, &path, None).await?)?, &id)?;
    let never = visit(&running, "/p/0000", None).await?;

    let end = json!({"type": "unlinkFile", "id": id, "folder": false});
    owner.done(end).await?;
    let ended = visit(&running, &path, None).await?;

    assert_eq!((never.status, ended.status), (404, 404));
    assert_eq!(ended.body, never.body);
    assert_eq!(running.get(&file, &[]).await?.status, 404);

    // Nor does one whose file is gone.
    let path = linked(&mut owner, &id, false, None).await?;
    owner.done(json!({"type": "removeItem", "id": id})).await?;
    let gone = visit(&running, &path, None).await?;
    assert_eq!((gone.status, gone.body), (404, never.body));
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn wrong_passwords_of_a_file_link_are_made_to_wait() -> Result<()> {
    let (running, mut owner, id) = one_document("lista.txt", "leite").await?;
    let path = linked(&mut owner, &id, false, Some("certa")).await?;

    let asked = visit(&running, &path, None).await?;
    let mut statuses = Vec::new();
    for _ in 0..8 {
        statuses.push(visit(&running, &path, Some("errada")).await?.status);
    }

    assert_eq!(asked.status, 401);
    for told in ["lista", "ticket"] {
        assert!(!asked.body.contains(told), "{}", asked.body);
    }
    assert_eq!(statuses[0], 403, "{statuses:?}");
    assert_eq!(statuses.last(), Some(&429), "{statuses:?}");
    assert_eq!(visit(&running, &path, Some("certa")).await?.status, 429);
    running.server.shutdown().await;
    Ok(())
}

/// What a link gives is what it holds: another file named in its address, or a ticket written by
/// hand or of another link, gives nothing.
#[tokio::test]
async fn a_link_gives_nothing_but_what_it_holds() -> Result<()> {
    let running = Running::public().await?;
    let mut owner = running.tab().await?;
    let cookie = running.cookie.clone();
    let given = running.document(&cookie, "dada.txt", "sim").await?;
    let kept = running.document(&cookie, "guardada.txt", "não").await?;
    let path = linked(&mut owner, &given, false, Some("certa")).await?;
    let shown = opened(&visit(&running, &path, Some("certa")).await?)?;
    let other = linked(&mut owner, &kept, false, None).await?;
    let others = opened(&visit(&running, &other, None).await?)?;

    let own = download_path(&path, &shown, &given)?;
    assert_eq!(running.get(&own, &[]).await?.status, 200);
    for refused in [
        download_path(&path, &shown, &kept)?,
        download_path(&path, &others, &given)?,
        format!("{path}/9999999999999.0000/{given}"),
        format!("{own}0"),
        format!("/p/0000{}", &own[path.len()..]),
    ] {
        assert_eq!(running.get(&refused, &[]).await?.status, 404, "{refused}");
    }

    // A new password ends what was opened with the one before.
    linked(&mut owner, &given, false, Some("outra")).await?;
    assert_eq!(running.get(&own, &[]).await?.status, 404);
    running.server.shutdown().await;
    Ok(())
}

/// A link brought back with its folder would open again to who was sent it, after the person took
/// it away; and one that cannot be written would keep the folder in the bin.
#[tokio::test]
async fn a_folder_back_from_the_bin_is_shared_as_it_was_and_has_no_link() -> Result<()> {
    let House {
        running,
        mut bia,
        mut theo,
        ..
    } = house(Running::public().await?).await?;
    let file = running
        .document(&bia.cookie, "roteiro.txt", "dia 1")
        .await?;
    let folder = folder_of(&mut bia.tab, "Viagem").await?;
    moved(&mut bia.tab, &file, &folder).await?;
    let entries = json!([{"person": theo.id, "changes": false}]);
    bia.tab.done(access(&folder, true, entries)).await?;
    let path = linked(&mut bia.tab, &folder, true, None).await?;

    let command = json!({"type": "removeFileFolder", "id": folder});
    bia.tab.done(command).await?;
    let seen = listed(&mut theo.tab).await?;
    assert!(named(&seen, "files", "roteiro.txt").is_none(), "{seen}");
    let command = json!({"type": "binBack", "id": folder});
    let back = bia.tab.reply_to(command, "broughtBack").await?;

    assert_eq!(back["missing"], json!(["link"]), "{back}");
    let seen = listed(&mut theo.tab).await?;
    assert!(named(&seen, "files", "roteiro.txt").is_some(), "{seen}");
    assert_eq!(visit(&running, &path, None).await?.status, 404);
    running.server.shutdown().await;
    Ok(())
}

/// Lending on what another lent would hand it to people its owner never chose.
#[tokio::test]
async fn what_another_lent_is_neither_linked_nor_shared_on() -> Result<()> {
    let House {
        running,
        mut owner,
        mut bia,
        mut theo,
    } = house(Running::public().await?).await?;
    let mut carla = running.takes_part(&mut owner, "Carla").await?;
    let lent = running
        .document(&bia.cookie, "segredo.txt", "só com Théo")
        .await?;
    let entries = json!([{"person": theo.id, "changes": true}]);
    bia.tab.done(access(&lent, false, entries)).await?;

    let link = json!({"type": "linkFile", "id": lent, "folder": false, "days": 7});
    theo.tab.refused(link).await?;
    let entries = json!([{"person": carla.id, "changes": false}]);
    theo.tab
        .refused(access(&lent, false, entries.clone()))
        .await?;
    let folder = folder_of(&mut theo.tab, "Minha").await?;
    moved(&mut theo.tab, &lent, &folder).await?;
    theo.tab.done(access(&folder, true, entries)).await?;

    let seen = listed(&mut carla.tab).await?;
    assert!(named(&seen, "files", "segredo.txt").is_none(), "{seen}");
    assert_eq!(running.documented(&carla.cookie, &lent).await?.status, 404);
    // Theirs is not the folder's: a link to it leaves what was lent out.
    let path = linked(&mut theo.tab, &folder, true, None).await;
    if let Ok(path) = path {
        let answer = visit(&running, &path, None).await?;
        assert!(!answer.body.contains("segredo"), "{}", answer.body);
    }
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_shared_file_is_seen_and_changed_only_as_said() -> Result<()> {
    let House {
        running,
        mut bia,
        mut theo,
        ..
    } = house(Running::start().await?).await?;
    let id = running.document(&bia.cookie, "conta.txt", "luz 80").await?;
    let before = listed(&mut theo.tab).await?;
    assert!(named(&before, "files", "conta.txt").is_none(), "{before}");
    assert_eq!(running.documented(&theo.cookie, &id).await?.status, 404);
    let ask = json!({"type": "fileText", "fileId": id});
    theo.tab.refused(ask.clone()).await?;

    let entries = json!([{"person": theo.id, "changes": false}]);
    bia.tab.done(access(&id, false, entries)).await?;

    let now = listed(&mut theo.tab).await?;
    assert!(named(&now, "files", "conta.txt").is_some(), "{now}");
    let given = running.documented(&theo.cookie, &id).await?;
    assert_eq!((given.status, given.body.as_str()), (200, "luz 80"));
    let text = text_of(&mut theo.tab, &id).await?;
    let why = theo.tab.refused(save(&id, "luz 90", &text)).await?;
    assert!(why.contains("only be read"), "{why}");
    // Only whose it is says who else sees it.
    let more = json!([{"person": theo.id, "changes": true}]);
    theo.tab.refused(access(&id, false, more.clone())).await?;

    bia.tab.done(access(&id, false, more)).await?;
    theo.tab.done(save(&id, "luz 90", &text)).await?;
    assert_eq!(running.documented(&bia.cookie, &id).await?.body, "luz 90");

    bia.tab.done(access(&id, false, json!([]))).await?;
    theo.tab.refused(ask).await?;
    assert_eq!(running.documented(&theo.cookie, &id).await?.status, 404);
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn what_is_in_a_folder_follows_it() -> Result<()> {
    let House {
        running,
        mut bia,
        mut theo,
        ..
    } = house(Running::start().await?).await?;
    let outer = folder_of(&mut bia.tab, "Casa nova").await?;
    let inner = new_id();
    let command = json!({"type": "putFileFolder", "id": inner, "name": "Notas", "parent": outer});
    bia.tab.done(command).await?;
    let id = running.document(&bia.cookie, "obra.txt", "tinta").await?;
    moved(&mut bia.tab, &id, &inner).await?;

    let entries = json!([{"person": theo.id, "changes": false}]);
    bia.tab.done(access(&outer, true, entries)).await?;

    let seen = listed(&mut theo.tab).await?;
    let file = named(&seen, "files", "obra.txt").context("not followed")?;
    assert_eq!(file["shared"], json!([inner]), "{seen}");
    let folder = named(&seen, "folders", "Casa nova").context("no folder")?;
    assert_eq!(folder["of"], bia.id.as_str(), "{seen}");
    // It is not theirs to rename, remove or fill.
    let command = json!({"type": "putFileFolder", "id": outer, "name": "Minha"});
    theo.tab.refused(command).await?;
    let command = json!({"type": "removeFileFolder", "id": outer});
    theo.tab.answered(command).await?;
    let own = running.document(&theo.cookie, "meu.txt", "x").await?;
    let command = json!({"type": "moveFile", "fileId": own, "folderId": outer});
    theo.tab.refused(command).await?;
    assert!(named(&listed(&mut bia.tab).await?, "folders", "Casa nova").is_some());

    bia.tab
        .done(json!({"type": "moveFile", "fileId": id}))
        .await?;
    let after = listed(&mut theo.tab).await?;
    assert!(named(&after, "files", "obra.txt").is_none(), "{after}");
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn a_file_more_open_than_its_folder_is_said() -> Result<()> {
    let House {
        running,
        mut bia,
        theo,
        ..
    } = house(Running::start().await?).await?;
    let folder = folder_of(&mut bia.tab, "Contas").await?;
    let id = running.document(&bia.cookie, "conta.txt", "80").await?;
    moved(&mut bia.tab, &id, &folder).await?;
    let ask = json!({"type": "fileAccess", "id": id, "folder": false});
    let shut = bia.tab.reply_to(ask.clone(), "fileSharing").await?;
    assert!(shut["widerThan"].is_null(), "{shut}");

    let entries = json!([{"person": theo.id, "changes": false}]);
    bia.tab.done(access(&id, false, entries)).await?;

    let wide = bia.tab.reply_to(ask, "fileSharing").await?;
    assert_eq!(wide["widerThan"], "Contas", "{wide}");
    assert_eq!(wide["sets"], true, "{wide}");
    assert_eq!(wide["owner"], bia.id.as_str(), "{wide}");
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn favourites_and_what_was_opened_are_of_each_person() -> Result<()> {
    let House {
        running,
        mut owner,
        mut bia,
        ..
    } = house(Running::start().await?).await?;
    let id = running.document(&running.cookie, "mapa.txt", "x").await?;
    // Both see it, so that what each did with it is all that may differ.
    let entries = json!([{"person": bia.id, "changes": false}]);
    owner.done(access(&id, false, entries)).await?;

    let mark = json!({"type": "markFile", "id": id, "folder": false, "favourite": true});
    owner.done(mark).await?;
    let open = json!({"type": "openedFile", "id": id, "folder": false});
    owner.done(open).await?;

    let mine = listed(&mut owner).await?;
    let file = named(&mine, "files", "mapa.txt").context("no file")?;
    assert_eq!(file["favourite"], true, "{mine}");
    assert!(file["openedAt"].as_i64().is_some(), "{mine}");
    let theirs = listed(&mut bia.tab).await?;
    let file = named(&theirs, "files", "mapa.txt").context("no file")?;
    assert!(
        file["favourite"].is_null() && file["openedAt"].is_null(),
        "{theirs}"
    );
    running.server.shutdown().await;
    Ok(())
}

/// One message of who has this tab, answered by `bot`, and what was answered.
async fn asks(tab: &mut Tab, bot: &str, text: &str) -> Result<String> {
    let id = new_id();
    let mut view = View::default();
    tab.converse(&id, &mut view, create(&id, bot, text), 2)
        .await?;
    Ok(view.answer().context("no answer")?.to_owned())
}

#[tokio::test]
async fn a_bot_reaches_what_the_person_who_asks_does() -> Result<()> {
    let House {
        running,
        mut owner,
        mut bia,
        mut theo,
    } = house(Running::start().await?).await?;
    let nina = owner.new_agent("Nina").await?;
    let id = running
        .document(&bia.cookie, "plano.txt", "Lisboa em maio")
        .await?;
    let open = r#"tool file_open {"name":"plano.txt"}"#;
    let change = r#"tool file_change {"name":"plano.txt","text":"Porto","version":0}"#;

    // Refused, and not only left unanswered: the tool did run.
    let shut = asks(&mut theo.tab, &nina, open).await?;
    assert!(shut.starts_with("error:"), "{shut}");

    let entries = json!([{"person": theo.id, "changes": false}]);
    bia.tab.done(access(&id, false, entries)).await?;

    let read = asks(&mut theo.tab, &nina, open).await?;
    assert!(read.contains("Lisboa em maio"), "{read}");
    let written = asks(&mut theo.tab, &nina, change).await?;
    assert!(written.starts_with("error:"), "{written}");
    assert_eq!(
        running.documented(&bia.cookie, &id).await?.body,
        "Lisboa em maio"
    );
    running.server.shutdown().await;
    Ok(())
}

#[tokio::test]
async fn the_bots_of_a_project_share_a_folder_once_it_is_made() -> Result<()> {
    let House {
        running,
        mut owner,
        mut bia,
        ..
    } = house(Running::start().await?).await?;
    let nina = owner.new_agent("Nina").await?;
    let project = owner.workspace["project"]["id"].clone();
    let before = listed(&mut owner).await?;
    let common = |list: &Value| {
        let folders = list["folders"].as_array()?;
        folders.iter().find(|one| one["common"] == project).cloned()
    };
    assert!(common(&before).is_none(), "{before}");

    let make = json!({"type": "makeCommonFolder", "projectId": project});
    owner.done(make).await?;
    let folder = common(&listed(&mut bia.tab).await?).context("not seen")?;
    let folder = folder["id"].as_str().context("no id")?;
    let id = running.document(&bia.cookie, "recado.txt", "regar").await?;
    moved(&mut bia.tab, &id, folder).await?;

    let told = asks(&mut owner, &nina, "tool folder_files {}").await?;
    assert!(told.contains("recado.txt"), "{told}");
    assert!(named(&listed(&mut owner).await?, "files", "recado.txt").is_some());

    let out = json!({"type": "takeFromCommon", "fileId": id, "folderId": folder});
    bia.tab.done(out).await?;
    let told = asks(&mut owner, &nina, "tool folder_files {}").await?;
    assert!(!told.contains("recado.txt"), "{told}");
    running.server.shutdown().await;
    Ok(())
}

/// A file a bot makes goes where the person keeps those like it.
#[tokio::test]
async fn a_file_a_bot_makes_is_put_with_those_like_it() -> Result<()> {
    let running = Running::start().await?;
    let mut owner = running.tab().await?;
    let nina = owner.new_agent("Nina").await?;
    let folder = folder_of(&mut owner, "Relatórios").await?;
    let kept = running
        .document(&running.cookie, "relatorio-maio.md", "x")
        .await?;
    moved(&mut owner, &kept, &folder).await?;

    let make = r#"tool file_make {"name":"relatorio-junho","format":"md","about":"junho","content":[{"text":"x"}]}"#;
    let said = asks(&mut owner, &nina, make).await?;

    assert!(said.contains("Relatórios"), "{said}");
    let list = listed(&mut owner).await?;
    let file = named(&list, "files", "relatorio-junho.md").context("not listed")?;
    assert_eq!(file["folder"], folder.as_str(), "{list}");
    running.server.shutdown().await;
    Ok(())
}
