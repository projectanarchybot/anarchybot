//! What the menu by the clock says, in the language of the system.

use anarchy_platform::program;

pub(crate) struct Words {
    pub(crate) on: &'static str,
    /// After `on`, with one bot and with more: `{n}` stands for how many.
    pub(crate) working: [&'static str; 2],
    pub(crate) waiting: [&'static str; 2],
    pub(crate) stopped: &'static str,
    pub(crate) open: &'static str,
    pub(crate) phone: &'static str,
    pub(crate) settings: &'static str,
    pub(crate) stop: &'static str,
}

const PT: Words = Words {
    on: "Ligado",
    working: ["1 bot em atividade", "{n} bots em atividade"],
    waiting: [
        "1 solicitação de aprovação",
        "{n} solicitações de aprovação",
    ],
    stopped: "Parado",
    open: "Abrir",
    phone: "Entrar no celular",
    settings: "Configurações",
    stop: "Parar tudo",
};

const EN: Words = Words {
    on: "On",
    working: ["1 bot active", "{n} bots active"],
    waiting: ["1 approval request", "{n} approval requests"],
    stopped: "Stopped",
    open: "Open",
    phone: "Sign in on your phone",
    settings: "Settings",
    stop: "Stop everything",
};

const ES: Words = Words {
    on: "Encendido",
    working: ["1 bot en actividad", "{n} bots en actividad"],
    waiting: ["1 solicitud de aprobación", "{n} solicitudes de aprobación"],
    stopped: "Detenido",
    open: "Abrir",
    phone: "Entrar en el celular",
    settings: "Ajustes",
    stop: "Detener todo",
};

pub(crate) fn words() -> &'static Words {
    of(program::language().as_deref().unwrap_or_default())
}

fn of(language: &str) -> &'static Words {
    let language = language.to_ascii_lowercase();
    if language.starts_with("pt") {
        &PT
    } else if language.starts_with("es") {
        &ES
    } else {
        &EN
    }
}

#[cfg(test)]
pub(crate) const PORTUGUESE: &Words = &PT;

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};

    use super::*;

    /// Catches a system in Spanish or Portuguese that reads the menu in English.
    #[test]
    fn the_menu_speaks_the_language_of_the_system() -> Result<()> {
        ensure!(of("pt_BR.UTF-8").open == "Abrir" && of("pt-PT").phone == PT.phone);
        ensure!(of("es_AR.UTF-8").settings == "Ajustes");
        ensure!(of("fr_FR.UTF-8").settings == "Settings" && of("").open == "Open");
        Ok(())
    }
}
