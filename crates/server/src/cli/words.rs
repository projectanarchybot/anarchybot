//! What the commands say, in the language of the system, and their two colours.

use std::{
    env,
    io::{self, IsTerminal as _},
};

use anarchy_platform::program;

pub(super) struct Words {
    pub(super) on: &'static str,
    pub(super) on_for: &'static str,
    pub(super) off: &'static str,
    pub(super) disk_full: &'static str,
    pub(super) database_damaged: &'static str,
    pub(super) offline: &'static str,
    pub(super) copy_late: &'static str,
    pub(super) version: &'static str,
    /// Days, hours and minutes, one and more than one.
    pub(super) units: [[&'static str; 2]; 3],
    pub(super) certificate: &'static str,
    pub(super) commands: [(&'static str, &'static str); 8],
    pub(super) open_to_get_in: &'static str,
    pub(super) another_device: &'static str,
    pub(super) not_installed: &'static str,
    pub(super) which_account: &'static str,
    pub(super) say_which_account: &'static str,
    pub(super) or_the_camera: &'static str,
    pub(super) not_signed_in: &'static str,
    pub(super) sign_in_at: &'static str,
    pub(super) shows_code: &'static str,
    pub(super) in_an_account: &'static str,
    pub(super) not_joined: &'static str,
    pub(super) word_refused: &'static str,
    pub(super) updated_by_system: &'static str,
    pub(super) removed_by_system: &'static str,
}

pub(super) const EN: Words = Words {
    on: "On",
    on_for: "On for",
    off: "Not running. To start it: anarchy-bot start",
    disk_full: "The disk is almost full.",
    database_damaged: "The database is damaged: restore a backup.",
    offline: "No internet connection.",
    copy_late: "No backup was made in the last two days.",
    version: "version",
    units: [["day", "days"], ["hour", "hours"], ["minute", "minutes"]],
    certificate: "certificate",
    commands: [
        ("setup", "change how it is installed"),
        ("link", "get in on another device"),
        ("account", "sign in to Claude or Codex"),
        ("update", "update, with a backup first"),
        ("backup", "keep a copy now"),
        ("logs", "see what happened"),
        ("stop", "stop it"),
        ("uninstall", "remove it, keeping the data"),
    ],
    open_to_get_in: "Open this to get in. It works once, within two minutes:",
    another_device: "For another device: anarchy-bot link",
    not_installed: "anarchy-bot was not installed here by its installer",
    which_account: "Which account? 1) Claude  2) ChatGPT (Codex)",
    say_which_account: "say which: anarchy-bot account claude, or anarchy-bot account codex",
    or_the_camera: "Or point the camera of your phone here:",
    not_signed_in: "it did not sign in: run it again",
    sign_in_at: "Sign in at:",
    shows_code: "and check that the page shows the code",
    in_an_account: "This computer is in an account already, as",
    not_joined: "It was not joined to an account: run anarchy-bot setup again",
    word_refused: "The line was already used or is too old: ask the app for a new one",
    updated_by_system: "A package of the system installed it: open the newer package to update",
    removed_by_system: "A package of the system installed it. To remove it, keeping the data:",
};

pub(super) const PT: Words = Words {
    on: "Ligado",
    on_for: "Ativo há",
    off: "Desligado. Para ligar: anarchy-bot start",
    disk_full: "O disco está quase cheio.",
    database_damaged: "O banco de dados está danificado: restaure um backup.",
    offline: "Sem conexão com a internet.",
    copy_late: "Nenhum backup foi feito nos últimos dois dias.",
    version: "versão",
    units: [["dia", "dias"], ["hora", "horas"], ["minuto", "minutos"]],
    certificate: "certificado",
    commands: [
        ("setup", "mudar a instalação"),
        ("link", "entrar em outro aparelho"),
        ("account", "entrar no Claude ou no Codex"),
        ("update", "atualizar, com backup antes"),
        ("backup", "fazer um backup agora"),
        ("logs", "ver o que aconteceu"),
        ("stop", "parar"),
        ("uninstall", "desinstalar, guardando os dados"),
    ],
    open_to_get_in: "Abra este link para entrar. Vale uma vez, por dois minutos:",
    another_device: "Para outro aparelho: anarchy-bot link",
    not_installed: "o anarchy-bot não foi instalado aqui pelo instalador dele",
    which_account: "Qual conta? 1) Claude  2) ChatGPT (Codex)",
    say_which_account: "diga qual: anarchy-bot account claude, ou anarchy-bot account codex",
    or_the_camera: "Ou aponte a câmera do celular:",
    not_signed_in: "não entrou na conta: execute novamente",
    sign_in_at: "Entre na sua conta em:",
    shows_code: "e confira se a página mostra o código",
    in_an_account: "Este computador já está numa conta, como",
    not_joined: "Não entrou em uma conta: execute anarchy-bot setup novamente",
    word_refused: "A linha já foi usada ou venceu: peça outra no app",
    updated_by_system: "Foi instalado por um pacote do sistema: abra o pacote novo para atualizar",
    removed_by_system: "Foi instalado por um pacote do sistema. Para remover, guardando os dados:",
};

impl Words {
    /// What is typed in place of `update` or `uninstall` where a package of the system did it.
    pub(super) fn by_the_system(&self, package: &str, verb: &str) -> String {
        let tool = if package == "deb" { "apt" } else { "dnf" };
        match verb {
            "uninstall" => format!("{} sudo {tool} remove anarchy-bot", self.removed_by_system),
            _ => self.updated_by_system.to_owned(),
        }
    }
}

pub(super) fn here() -> &'static Words {
    let portuguese =
        program::language().is_some_and(|language| language.to_ascii_lowercase().starts_with("pt"));
    if portuguese { &PT } else { &EN }
}

/// Only in a terminal, and never when asked for none (<https://no-color.org>).
pub(super) fn colour() -> bool {
    io::stdout().is_terminal() && env::var_os("NO_COLOR").is_none_or(|value| value.is_empty())
}

pub(super) fn good(line: &str) {
    painted("32", line);
}

pub(super) fn bad(line: &str) {
    painted("31", line);
}

fn painted(code: &str, line: &str) {
    if colour() {
        println!("\x1b[{code}m{line}\x1b[0m");
    } else {
        println!("{line}");
    }
}
