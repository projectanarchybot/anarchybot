//! What the notices say. A push service and a Telegram chat show text as it comes, so these are
//! the only words the server writes for a person.

use anarchy_store::Language;

pub(super) struct Words {
    pub(super) request: &'static str,
    pub(super) answered: &'static str,
    pub(super) failed: &'static str,
    pub(super) routine_failed: &'static str,
    pub(super) automation_off: &'static str,
    pub(super) too_often: &'static str,
    pub(super) near_limit: &'static str,
    pub(super) limit_reached: &'static str,
    pub(super) allow: &'static str,
    pub(super) refuse: &'static str,
    pub(super) allowed: &'static str,
    pub(super) refused: &'static str,
    pub(super) expired: &'static str,
    pub(super) already_answered: &'static str,
    pub(super) too_long: &'static str,
    pub(super) tied: &'static str,
    pub(super) no_conversation: &'static str,
    pub(super) reminder: &'static str,
    /// Before the time of one that went by.
    pub(super) was_due: &'static str,
    /// How a day and an hour are written.
    pub(super) time: &'static str,
    pub(super) done: &'static str,
    pub(super) in_an_hour: &'static str,
    pub(super) tomorrow: &'static str,
    pub(super) noted: &'static str,
    pub(super) already_moved: &'static str,
}

const PT: Words = Words {
    request: "Espera a sua permissão",
    answered: "Respondeu",
    failed: "Não conseguiu responder",
    routine_failed: "A rotina falhou",
    automation_off: "A automação foi desligada: um bot ou uma pasta dela não existe mais",
    too_often: "A automação foi desligada: rodou vezes demais em uma hora",
    near_limit: "O time já gastou 80% do limite do mês",
    limit_reached: "O limite do mês acabou. Ninguém começa outra resposta.",
    allow: "Autorizar uma vez",
    refuse: "Recusar",
    allowed: "Autorizado",
    refused: "Recusado",
    expired: "O pedido venceu",
    already_answered: "Este pedido já foi respondido",
    too_long: "O pedido é grande demais para mostrar aqui. Responda pela tela.",
    tied: "Conectado. Os avisos chegam aqui.",
    no_conversation: "Ainda não há uma conversa para receber esta mensagem.",
    reminder: "Lembrete",
    was_due: "Era para ",
    time: "%d/%m %H:%M",
    done: "Feito",
    in_an_hour: "Em 1 hora",
    tomorrow: "Amanhã",
    noted: "Anotado",
    already_moved: "Isto já mudou",
};

const EN: Words = Words {
    request: "Is waiting for your permission",
    answered: "Answered",
    failed: "Could not answer",
    routine_failed: "The routine failed",
    automation_off: "The automation was turned off: one of its bots or folders is gone",
    too_often: "The automation was turned off: it ran too many times in an hour",
    near_limit: "The team already spent 80% of the limit of the month",
    limit_reached: "The limit of the month is over. Nobody starts another answer.",
    allow: "Allow once",
    refuse: "Refuse",
    allowed: "Allowed",
    refused: "Refused",
    expired: "The request expired",
    already_answered: "This request was already answered",
    too_long: "The request is too long to show here. Answer it on the screen.",
    tied: "Connected. Notices arrive here.",
    no_conversation: "There is no conversation to take this message yet.",
    reminder: "Reminder",
    was_due: "It was due ",
    time: "%b %-d, %H:%M",
    done: "Done",
    in_an_hour: "In 1 hour",
    tomorrow: "Tomorrow",
    noted: "Noted",
    already_moved: "This already changed",
};

pub(super) const fn of(language: Language) -> &'static Words {
    match language {
        Language::Pt => &PT,
        Language::En => &EN,
    }
}
