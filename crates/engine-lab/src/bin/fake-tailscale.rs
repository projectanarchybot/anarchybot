//! Imitates the parts of the `tailscale` program that the server uses: `status --json`,
//! `serve` and `cert`, as its documentation says them. What it says and what it has on is kept in
//! a file beside the program it was started as, and every start is noted in another.

use std::{
    env, fs,
    io::{self, Write},
    path::PathBuf,
    process::exit,
};

use serde_json::{Value, json};

fn main() -> io::Result<()> {
    let args: Vec<String> = env::args().collect();
    let started_as = args[0].strip_suffix(env::consts::EXE_SUFFIX);
    let started_as = started_as.unwrap_or(&args[0]);
    let beside = |suffix: &str| PathBuf::from(format!("{started_as}.{suffix}"));
    let words: Vec<&str> = args.iter().skip(1).map(String::as_str).collect();
    let mut log = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(beside("log"))?;
    writeln!(log, "{}", words.join(" "))?;
    let state_file = beside("json");
    let mut state: Value = serde_json::from_str(&fs::read_to_string(&state_file)?)?;
    let name = state["name"].as_str().unwrap_or_default().to_owned();
    match words.as_slice() {
        ["status", "--json"] => {
            let domains = state["certificates"]
                .as_bool()
                .unwrap_or(true)
                .then_some([name.as_str()]);
            println!(
                "{}",
                json!({
                    "BackendState": state["backend"].as_str().unwrap_or("Running"),
                    "Self": {"DNSName": format!("{name}.")},
                    "CertDomains": domains,
                })
            );
            return Ok(());
        }
        ["serve", "status", "--json"] => {
            match &state["serving"] {
                Value::Null => println!("{{}}"),
                serving => println!("{serving}"),
            }
            return Ok(());
        }
        ["cert", "--cert-file", "-", "--key-file", "-", asked] if *asked == name => return Ok(()),
        _ if state["denied"] == true => {
            eprintln!("Access denied: serve config denied");
            exit(1);
        }
        ["serve", "--bg", "--https=443", target] => {
            let handlers = json!({"/": {"Proxy": target}});
            state["serving"] = json!({
                "TCP": {"443": {"HTTPS": true}},
                "Web": {format!("{name}:443"): {"Handlers": handlers}},
            });
        }
        ["serve", "--https=443", "--set-path=/", "off"] => state["serving"] = Value::Null,
        _ => {
            eprintln!("this is not a command the server should run");
            exit(2);
        }
    }
    fs::write(state_file, state.to_string())
}
