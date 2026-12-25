//! Stands for `op`, the program of 1Password: it lists and gives the logins written in
//! `items.json` beside it, to whoever has the token.

use std::{env, fs, path::PathBuf};

use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};

fn main() -> Result<()> {
    let mut args = env::args_os();
    let program = PathBuf::from(args.next().context("no name")?);
    let args: Vec<_> = args.map(|one| one.to_string_lossy().into_owned()).collect();
    let token = env::var("OP_SERVICE_ACCOUNT_TOKEN");
    ensure!(token.is_ok_and(|one| one == "ops_good"), "invalid token");
    let items = fs::read(program.with_file_name("items.json"))?;
    let items: Vec<Value> = serde_json::from_slice(&items)?;
    let said = match args.get(1).map(String::as_str) {
        Some("list") => items
            .iter()
            .enumerate()
            .map(|(at, item)| {
                json!({"id": at.to_string(), "title": "Shop", "vault": {"id": "v1"},
                    "urls": [{"href": item["url"]}]})
            })
            .collect(),
        Some("get") => {
            let at: usize = args.get(2).context("no id")?.parse()?;
            let item = items.get(at).context("no item")?;
            json!({"fields": [
                {"purpose": "USERNAME", "value": item["user"]},
                {"purpose": "PASSWORD", "value": item["password"]},
            ]})
        }
        _ => anyhow::bail!("not asked of a vault"),
    };
    println!("{said}");
    Ok(())
}
