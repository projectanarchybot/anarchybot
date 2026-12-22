//! The skills over the socket: saving, going back, what waits and reading a folder.

use super::*;

#[tokio::test]
async fn a_skill_is_kept_and_a_suggestion_is_counted_until_answered() -> Result<()> {
    let Team {
        running,
        mut tab,
        nina,
    } = Team::start().await?;
    let id = new_id();
    let put = |text: &str, version: u32| {
        json!({"type": "putSkill", "skill": {
            "id": id, "name": "Pix", "about": "Cobra", "text": text, "icon": "flask",
            "color": "green", "version": version, "agentIds": [nina],
        }})
    };
    let skill = tab.reply_to(put("um", 0), "skill").await?;
    assert_eq!(skill["version"], 1);
    tab.done(put("dois", 1)).await?;
    let (_, reason) = tab.refusal(put("três", 1)).await?;
    assert_eq!(reason, "changed");
    tab.workspace_where(|it| it["skillsRev"] == 2).await?;
    let command = json!({"type": "restoreSkillVersion", "id": id, "version": 1});
    let skill = tab.reply_to(command, "skill").await?;
    assert_eq!(
        (skill["text"].as_str(), skill["version"].as_u64()),
        (Some("um"), Some(3))
    );
    let command = json!({"type": "skillVersions", "id": id});
    let versions = tab.reply_to(command, "skillVersions").await?;
    assert_eq!(versions[0]["text"], "dois");

    let proposed =
        r#"tool propose_skill {"name":"Pix","about":"Cobra","text":"quatro","reason":"faltou"}"#;
    tab.done(create(&new_id(), &nina, proposed)).await?;
    tab.workspace_where(|it| it["skillProposals"] == 1).await?;
    let overview = tab.reply_to(json!({"type": "skills"}), "skills").await?;
    assert_eq!(overview["skills"][0]["agentIds"][0], nina.as_str());
    let proposal = overview["proposals"][0]["id"].clone();
    tab.done(json!({"type": "refuseSkillProposal", "id": proposal}))
        .await?;
    tab.workspace_where(|it| it["skillProposals"].is_null())
        .await?;

    let command = json!({"type": "skillFolder", "path": "/does/not/exist"});
    let (_, reason) = tab.refusal(command).await?;
    assert_eq!(reason, "folder");
    tab.done(json!({"type": "removeSkill", "id": id})).await?;
    let overview = tab.reply_to(json!({"type": "skills"}), "skills").await?;
    assert_eq!(overview, json!({"skills": [], "proposals": []}));
    running.server.shutdown().await;
    Ok(())
}
