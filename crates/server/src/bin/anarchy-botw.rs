//! `anarchy-botw`: runs `anarchy-bot.exe`, beside it, with no window at all. The shortcuts and the
//! start with Windows go through it, and so nothing flashes on the screen.

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::{env, process::ExitCode};

use anarchy_platform::process;

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let Ok(beside) = env::current_exe() else {
        return ExitCode::FAILURE;
    };
    let program = beside.with_file_name(format!("anarchy-bot{}", env::consts::EXE_SUFFIX));
    let mut command = tokio::process::Command::new(program);
    command.args(env::args_os().skip(1));
    process::without_window(&mut command);
    match command.status().await {
        Ok(status) if status.success() => ExitCode::SUCCESS,
        _ => ExitCode::FAILURE,
    }
}
