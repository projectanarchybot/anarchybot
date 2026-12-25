//! The skills of our own that the store gives: each in its form, saved as any skill and read by
//! a bot.

use std::collections::HashMap;

use anarchy_store::Engine;
use anyhow::{Context, Result, ensure};
use serde_json::json;

use super::{converse_and_wait, last_text, skills::draft, team_of_one};

const PORTUGUESE: (&str, [&str; 5]) = (
    include_str!("../../../../web/src/lib/words/pages/store-skills-pt.json"),
    [
        "Quando serve",
        "O que perguntar",
        "Passos",
        "Nunca",
        "Como fica a resposta",
    ],
);

const ENGLISH: (&str, [&str; 5]) = (
    include_str!("../../../../web/src/lib/words/pages/store-skills-en.json"),
    [
        "When it serves",
        "What to ask",
        "Steps",
        "Never",
        "How the answer looks",
    ],
);

#[tokio::test]
async fn the_twenty_skills_of_the_store_are_short_whole_and_readable() -> Result<()> {
    let mut keys = Vec::new();
    for (file, sections) in [PORTUGUESE, ENGLISH] {
        let skills: Vec<HashMap<String, String>> = serde_json::from_str(file)?;
        assert_eq!(skills.len(), 20);
        let of_this: Vec<String> = skills.iter().map(|one| one["key"].clone()).collect();
        if !keys.is_empty() {
            assert_eq!(of_this, keys);
        }
        keys = of_this;

        let (team, nina) = team_of_one(Engine::Claude, 2).await?;
        for one in &skills {
            let (key, text) = (&one["key"], &one["text"]);
            ensure!(text.len() < 2048, "{key} is too long");
            let told: Vec<_> = text
                .lines()
                .filter_map(|line| line.strip_prefix("## "))
                .collect();
            assert_eq!(told, sections, "{key}");
            let mut skill = draft(&one["name"], text, &[&nina]);
            skill.about = one["about"].clone();
            let saved = team.core.save_skill(skill, None).await;
            saved.with_context(|| key.clone())?;
        }
        let reads: Vec<_> = skills
            .iter()
            .map(|one| format!("tool read_skill {}", json!({ "name": one["name"] })))
            .collect();
        let asked = format!("all {}", reads.join(" && "));
        let id = converse_and_wait(&team, &nina, &asked).await?;
        let said = last_text(&team, &id).await?;
        for one in &skills {
            let read = said.contains(one["text"].trim());
            ensure!(read, "{} was not read", one["key"]);
        }
    }
    Ok(())
}
