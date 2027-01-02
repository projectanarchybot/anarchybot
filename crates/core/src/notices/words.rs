//! What the notices and the chats say. A push service and a chat show text as it comes, so these
//! are the only words the server writes for a person.

use anarchy_store::{FailureKind, Language, News, Price, Proposed, Receipt};

use crate::watches::money_of;

mod es;

/// What a note from one person of the house to another is said with.
pub(crate) struct NoteWords {
    /// Before who sent it.
    pub(crate) from: &'static str,
    /// Before whom it is for, as it is asked.
    pub(crate) to: &'static str,
    /// When who sent it has no name.
    pub(crate) someone: &'static str,
    /// Before the name of a note of their folder that would be made.
    pub(crate) create: &'static str,
    /// Before the name of one that would get more at its end.
    pub(crate) add_to: &'static str,
}

/// What the person is told when only they can sign in on a site, and why.
pub(crate) struct CallWords {
    /// What the notice says happened.
    pub(super) needed: &'static str,
    /// Before the site.
    pub(crate) enter: &'static str,
    pub(crate) refused: &'static str,
    pub(crate) code: &'static str,
    pub(crate) code_refused: &'static str,
    pub(crate) two_codes: &'static str,
    pub(crate) no_code: &'static str,
}

pub(super) struct Words {
    note: NoteWords,
    pub(super) call: CallWords,
    pub(super) request: &'static str,
    pub(super) answered: &'static str,
    pub(super) failed: &'static str,
    pub(super) routine_failed: &'static str,
    pub(super) watch_stopped: &'static str,
    pub(super) out_of_usual: &'static str,
    /// What a watched price did: fell, rose, is now at, and what changed of a page.
    moved: [&'static str; 4],
    /// Before the value it had.
    was: &'static str,
    pub(super) automation_off: &'static str,
    pub(super) no_access: &'static str,
    pub(super) not_sent: &'static str,
    pub(super) visitor_waits: &'static str,
    pub(super) sign_in_ended: &'static str,
    pub(super) open_there: &'static str,
    pub(super) allow_awake: &'static str,
    /// A step past its deadline, the first item of a list ready and a list done, in the order
    /// of [`FlowNews`](super::FlowNews).
    pub(super) flow: [&'static str; 4],
    pub(super) too_often: &'static str,
    /// After the number: of one conversation, and of more.
    pub(super) leaving: [&'static str; 2],
    /// With 30 days left at most, and with 7.
    pub(super) certificate_ending: [&'static str; 2],
    pub(super) near_limit: &'static str,
    pub(super) limit_reached: &'static str,
    pub(super) disk_filling: &'static str,
    pub(super) care_stuck: &'static str,
    pub(super) update_waiting: &'static str,
    /// Before the time it stopped answering, and before the time it was back.
    pub(super) away_from_to: [&'static str; 2],
    /// In the order of [`WhyOut`](super::WhyOut).
    pub(super) why_out: [&'static str; 5],
    /// By what takes most of the memory, in the order of [`Most`](super::Most).
    pub(super) memory_filling: [&'static str; 6],
    pub(super) tool_kept: &'static str,
    /// Under the name of the other server: that it keeps the copies of this one, or that its own
    /// are kept here.
    pub(super) copies_agreed: [&'static str; 2],
    pub(super) answer_reported: &'static str,
    pub(super) told_apart: &'static str,
    pub(super) stand_asked: &'static str,
    pub(super) standing: &'static str,
    pub(super) person_leaving: &'static str,
    pub(super) asks_to_join: &'static str,
    pub(super) came_in: &'static str,
    pub(super) handed_in: &'static str,
    pub(super) person_at_limit: &'static str,
    pub(super) allow: &'static str,
    pub(super) refuse: &'static str,
    pub(super) allowed: &'static str,
    pub(super) refused: &'static str,
    pub(super) expired: &'static str,
    pub(super) already_answered: &'static str,
    pub(super) too_long: &'static str,
    pub(super) tied: &'static str,
    /// Before and after the name of the account a chat was tied to.
    pub(super) tied_as: [&'static str; 2],
    /// Before and after the number a chat that wants to be tied is told.
    pub(super) tie_number: [&'static str; 2],
    pub(super) no_conversation: &'static str,
    pub(super) bots_paused: &'static str,
    pub(super) reminder: &'static str,
    pub(super) calling: &'static str,
    pub(super) another_may_pretend: &'static str,
    /// What the screen asks of who waits at the door.
    pub(super) at_the_door: &'static str,
    /// After the computer that asks for the backup kept here.
    pub(super) copy_asked: &'static str,
    /// After the device that got in by the name of the account.
    pub(super) got_in: &'static str,
    /// Before the time of one that went by.
    pub(super) was_due: &'static str,
    /// How a day and an hour are written.
    pub(super) time: &'static str,
    pub(super) done: &'static str,
    pub(super) in_an_hour: &'static str,
    pub(super) tomorrow: &'static str,
    pub(super) noted: &'static str,
    pub(super) already_moved: &'static str,
    /// A routine that failed three times in a row, by why: signed out, the limit of the service,
    /// an overloaded service, a conversation too long, anything else.
    gave_up: [&'static str; 5],
    pub(super) away: &'static str,
    /// The title and the text of the conversation where it is asked.
    away_title: &'static str,
    away_question: &'static str,
    /// What quiet hours held: one, and after the number of many.
    held: [&'static str; 2],
    /// To whoever may only look.
    pub(super) read_only: &'static str,
    pub(super) begins_anew: &'static str,
    /// Stands for a file sent with nothing written.
    pub(super) sent_a_file: &'static str,
    pub(super) cannot_hear: &'static str,
    pub(super) file_too_big: &'static str,
    pub(super) file_not_taken: &'static str,
    /// Before the name of a file that could not go.
    pub(super) file_not_sent: &'static str,
    pub(super) nothing_listed: &'static str,
    pub(super) listed: &'static str,
    pub(super) all_marked: &'static str,
    /// What only the person at the screen does, and how to get there without an address.
    pub(super) needs_you: &'static str,
    /// Under a serious request, and said when its yes is pressed.
    pub(super) code_first: &'static str,
    /// Before the tries left.
    pub(super) code_wrong: &'static str,
    pub(super) code_over: &'static str,
    pub(super) code_right: &'static str,
    /// The e-mail about a long wait: its subject, and before the sort of what is asked.
    pub(super) long_wait: [&'static str; 3],
    /// What a call for a proof of being human asks, whatever the bot wrote of it.
    pub(super) proof: &'static str,
    /// Of several requests told as one: what follows how many, what each sort of request is, one
    /// and several of it, what joins the last to the others, and what is said once none waits.
    pub(super) wait_for_you: &'static str,
    pub(super) sorts: [[&'static str; 2]; 6],
    pub(super) and: &'static str,
    pub(super) nothing_waits: &'static str,
    /// The reminder of an answer not looked at, and the notice asked for to try the ways.
    pub(super) unread: &'static str,
    pub(super) trial: &'static str,
    /// Before what a bot paid, before the site alone, between what was bought and the site, and
    /// before what is left of the day.
    paid: [&'static str; 4],
    pub(super) open_the_program: &'static str,
    /// What opens a list of choices where the service shows one.
    pub(super) pick: &'static str,
    /// The name of a spoken answer.
    pub(super) spoken: &'static str,
    /// Before what another wrote and the person passed on.
    pub(super) forwarded: &'static str,
    /// What the messages approved beforehand are written in, and what each says: of a request
    /// and of anything else. Who it is from goes in the blank.
    pub(super) template_language: &'static str,
    pub(super) templates: [(&'static str, &'static str); 2],
    /// The settings a bot shows before changing, each by its key.
    settings: [(&'static str, &'static str); 33],
    /// The values that are words, each as it is kept.
    values: [(&'static str, &'static str); 15],
    /// Ahead of the name of what something is taken to be before.
    ahead: &'static str,
    /// Monday first.
    days: [&'static str; 7],
}

impl Words {
    pub(super) fn held_back(&self, count: u32) -> String {
        let [one, many] = self.held;
        if count == 1 {
            one.to_owned()
        } else {
            format!("{count} {many}")
        }
    }

    /// A change that waits for a yes: what, how it is and how it would be.
    pub(super) fn change(&self, change: &Proposed) -> String {
        let label = self
            .settings
            .iter()
            .find(|(key, _)| *key == change.setting)
            .map_or(change.setting.as_str(), |(_, label)| label);
        let said = |value: &str| -> String {
            if change.setting == "routine_days" {
                let day = |day: &str| {
                    let day = day.parse::<usize>().ok()?;
                    self.days.get(day.checked_sub(1)?).copied()
                };
                return value
                    .split(',')
                    .filter_map(day)
                    .collect::<Vec<_>>()
                    .join(", ");
            }
            if let Some(place) = value.strip_prefix("at:") {
                return format!("{place}º");
            }
            if let Some(name) = value.strip_prefix("before:") {
                return format!("{}{name}", self.ahead);
            }
            let word = self.values.iter().find(|(kept, _)| *kept == value);
            capitalized(word.map_or(value, |(_, word)| word))
        };
        // Several at once have no line of their own: each of theirs follows.
        let line = (!change.before.is_empty() || !change.after.is_empty()).then(|| {
            format!(
                "{label}: {} → {}",
                said(&change.before),
                said(&change.after)
            )
        });
        let mut told: Vec<String> = change.name.clone().into_iter().chain(line).collect();
        told.extend(change.also.iter().map(|one| self.change(one)));
        told.join("\n")
    }

    pub(super) fn gave_up_over(&self, failure: FailureKind) -> &'static str {
        let [signed_out, quota, overloaded, too_long, other] = self.gave_up;
        match failure {
            FailureKind::SignedOut => signed_out,
            FailureKind::QuotaExceeded => quota,
            FailureKind::Overloaded => overloaded,
            FailureKind::ContextFull => too_long,
            _ => other,
        }
    }
}

/// With a capital first, as a value is written before and after an arrow.
fn capitalized(word: &str) -> String {
    let mut letters = word.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}

/// A change of what is watched, in a title and, when it had a value, what it was.
pub(crate) fn news_words(language: Language, news: &News) -> (String, Option<String>) {
    let words = of(language);
    let [fell, rose, now_at, changed] = words.moved;
    let subject = news.watch.subject.as_deref().unwrap_or(&news.name);
    let Some(after) = &news.after else {
        return (format!("{subject} {changed}"), None);
    };
    let moved = match &news.before {
        Some(before) if before.currency == after.currency && after.cents < before.cents => fell,
        Some(before) if before.currency == after.currency => rose,
        _ => now_at,
    };
    let was = news.before.as_ref();
    let was = was.map(|before| format!("{} {}", words.was, money_of(before, language)));
    (
        format!("{subject} {moved} {}", money_of(after, language)),
        was,
    )
}

/// What a call to sign in on a site is said with.
pub(crate) fn call_words(language: Language) -> &'static CallWords {
    &of(language).call
}

/// The title and the question asked of who has not come for long.
pub(crate) fn note_words(language: Language) -> &'static NoteWords {
    &of(language).note
}

pub(crate) fn away_words(language: Language) -> (&'static str, &'static str) {
    let words = of(language);
    (words.away_title, words.away_question)
}

/// The names under which the owner has the service approve them.
pub(super) const REQUEST_TEMPLATE: &str = "bot_request";
pub(super) const NOTICE_TEMPLATE: &str = "bot_notice";

const PT: Words = Words {
    request: "Aguarda a sua permissão",
    answered: "Respondeu",
    failed: "Não conseguiu responder",
    routine_failed: "A rotina falhou",
    watch_stopped: "O site monitorado não respondeu. A verificação será menos frequente.",
    out_of_usual: "Algo saiu do normal",
    moved: ["caiu para", "subiu para", "agora está em", "mudou"],
    was: "Era",
    automation_off: "A automação foi desativada: um bot ou uma pasta dela não existe mais",
    no_access: "Parou: você não usa mais um dos bots",
    not_sent: "A mensagem agendada não foi enviada: não há bot para responder. \
        O texto está guardado.",
    visitor_waits: "Um visitante do site quer falar com uma pessoa.",
    sign_in_ended: "Encerrou o seu acesso. Entre novamente pela Loja.",
    open_there: "Abra a Loja no computador do servidor e conecte este serviço.",
    allow_awake: "Nas configurações, no computador do servidor, permita impedir a suspensão.",
    flow: [
        "Um passo atrasou",
        "O primeiro item está pronto para você ver",
        "A lista terminou",
        "Chegou pelo formulário",
    ],
    too_often: "A automação foi desativada: foi executada vezes demais em uma hora",
    leaving: [
        "conversa parada sai em 7 dias",
        "conversas paradas saem em 7 dias",
    ],
    certificate_ending: [
        "Um certificado digital vence em menos de 30 dias.",
        "Um certificado digital vence em menos de 7 dias.",
    ],
    near_limit: "A equipe já consumiu 80% do limite do mês",
    limit_reached: "O limite do mês foi atingido. Nenhuma nova resposta é iniciada.",
    disk_filling: "O disco está quase cheio. Veja o que pode ser liberado em Configurações.",
    care_stuck: "Cuidar sozinho não conseguiu liberar espaço. Verifique em Configurações.",
    update_waiting: "Uma nova versão aguarda há 7 noites, porque o servidor estava em uso. \
        Atualize em Configurações quando puder.",
    away_from_to: ["O servidor ficou fora de", "até"],
    why_out: [
        "Foi desligado.",
        "Foi reiniciado.",
        "Memória insuficiente.",
        "Faltou energia.",
        "O programa foi encerrado de forma inesperada.",
    ],
    memory_filling: [
        "A memória está quase cheia. O que mais ocupa: os bots no trabalho.",
        "A memória está quase cheia. O que mais ocupa: o navegador dos bots.",
        "A memória está quase cheia. O que mais ocupa: a voz.",
        "A memória está quase cheia. O que mais ocupa: este programa.",
        "A memória está quase cheia. O que mais ocupa: outros programas da máquina.",
        "A memória do servidor está quase cheia.",
    ],
    tool_kept: "A nova versão falhou no teste. A anterior continua.",
    copies_agreed: [
        "Passa a guardar os backups deste servidor.",
        "Os backups dele passam a ficar neste servidor.",
    ],
    answer_reported: "Uma resposta de um bot foi denunciada. Veja em Configurações.",
    told_apart: "Respondeu só para você",
    stand_asked: "Pede que você responda os pedidos enquanto está fora",
    standing: "Há um pedido aguardando a sua resposta",
    person_leaving: "Vai apagar a conta em 7 dias. O que dividiu com a casa passa ao dono.",
    asks_to_join: "Pediu acesso pelo seu link",
    came_in: "Já tem acesso",
    handed_in: "Enviou uma parte para sua aprovação",
    person_at_limit: "Atingiu o limite mensal. Aumentar?",
    allow: "Autorizar uma vez",
    refuse: "Recusar",
    allowed: "Autorizado",
    refused: "Recusado",
    expired: "O pedido venceu",
    already_answered: "Este pedido já foi respondido",
    too_long: "O pedido é grande demais para mostrar aqui. Responda pela tela.",
    tied: "Conectado. Os avisos chegam aqui.",
    tied_as: ["Conectado à conta de ", ". Os avisos chegam aqui."],
    tie_number: ["Para vincular esta conversa, toque em ", " no anarchy."],
    no_conversation: "Ainda não há uma conversa para receber esta mensagem.",
    bots_paused: "Os bots estão em pausa. Sua mensagem fica guardada e é respondida quando forem retomados.",
    reminder: "Lembrete",
    calling: "Está ligando para você",
    another_may_pretend: "Apareceu um certificado que este computador não solicitou: alguém pode se \
        passar por ele. Desative “De fora” em Configurações. O endereço deixa de trazer até \
        aqui, e em casa continua funcionando.",
    at_the_door: "É você entrando?",
    copy_asked: "Pede o backup guardado aqui. Confirme somente se o pedido é seu.",
    got_in: "Entrou neste computador. Se não foi você, remova o aparelho em Configurações.",
    was_due: "Era para ",
    time: "%d/%m %H:%M",
    done: "Feito",
    in_an_hour: "Em 1 hora",
    tomorrow: "Amanhã",
    noted: "Anotado",
    already_moved: "Isto já mudou",
    gave_up: [
        "A rotina falhou três vezes e foi desativada: a conta foi desconectada. Entre novamente e ative-a.",
        "A rotina falhou três vezes e foi desativada: o limite do serviço foi atingido. Ative-a quando voltar.",
        "A rotina falhou três vezes e foi desativada: o serviço estava sobrecarregado. Ative-a mais tarde.",
        "A rotina falhou três vezes e foi desativada: a conversa ficou longa demais. Use uma conversa nova a cada execução.",
        "A rotina falhou três vezes e foi desativada. O motivo está na conversa.",
    ],
    call: CallWords {
        needed: "Requer sua ação para entrar em um site. Abra o navegador e entre.",
        enter: "Entrar em",
        refused: "o site recusou a senha guardada. Entre pelo navegador e salve a senha certa em \
            Configurações.",
        code: "o site pede um código de entrada. Abra o navegador e escreva o código.",
        code_refused: "o site recusou o código de entrada. Abra o navegador e entre.",
        two_codes: "chegou mais de um código por e-mail. Abra o navegador e escreva o certo.",
        no_code: "o código não chegou por e-mail. Abra o navegador e entre.",
    },
    note: NoteWords {
        from: "Recado de",
        to: "Recado para",
        someone: "Recado",
        create: "Criar a nota",
        add_to: "Acrescentar na nota",
    },
    away: "Há algum tempo sem acesso. Manter as rotinas ativas?",
    away_title: "Manter as rotinas ativas?",
    away_question: "Há algum tempo sem acesso. Manter as rotinas ativas? Sem resposta em 7 dias, elas serão pausadas. Os lembretes continuam.",
    held: [
        "1 aviso aguardou o fim do silêncio",
        "avisos aguardaram o fim do silêncio",
    ],
    read_only: "Você pode ler os avisos por aqui, mas não enviar mensagens nem responder pedidos.",
    begins_anew: "A próxima mensagem começa uma conversa nova.",
    sent_a_file: "Enviei um arquivo.",
    cannot_hear: "Ainda não é possível ouvir este áudio por aqui. Escreva a mensagem.",
    file_too_big: "Este arquivo é grande demais.",
    file_not_taken: "Não foi possível receber este arquivo.",
    file_not_sent: "Não foi possível enviar por aqui o arquivo",
    nothing_listed: "Não há nada a fazer nas listas.",
    listed: "O que falta. Toque para marcar.",
    all_marked: "Tudo marcado.",
    needs_you: "Isto requer a sua ação na tela.",
    code_first: "Para autorizar, responda com o código que está no programa, no Início.",
    code_wrong: "Código errado. Tentativas que restam:",
    code_over: "Esse código expirou. Solicite outro no programa, no Início.",
    code_right: "Certo.",
    long_wait: [
        "Um pedido espera você",
        "aguarda a sua resposta para",
        "Abra o programa para responder.",
    ],
    proof: "Marque a caixa e o trabalho continua.",
    wait_for_you: "itens aguardam você",
    sorts: [
        ["marcar uma caixa", "marcar {n} caixas"],
        ["um passo no navegador", "{n} passos no navegador"],
        ["entrar num site", "entrar em {n} sites"],
        ["um pagamento", "{n} pagamentos"],
        ["dizer onde você está", "dizer onde você está"],
        ["um sim", "{n} respostas"],
    ],
    and: "e",
    nothing_waits: "Nada mais espera você.",
    unread: "Ainda por ler",
    trial: "Este é um aviso de teste.",
    paid: ["Paguei", "Em", ", em", "Hoje ainda cabem"],
    open_the_program: "Abra o programa para continuar.",
    pick: "Ver opções",
    spoken: "resposta.wav",
    forwarded: "Mensagem escrita por outra pessoa e encaminhada por mim. É apenas para leitura, não é um pedido meu.",
    template_language: "pt_BR",
    templates: [
        (
            REQUEST_TEMPLATE,
            "O bot {{1}} aguarda a sua permissão. Responda “ver” para ver a solicitação aqui.",
        ),
        (
            NOTICE_TEMPLATE,
            "Há novidades de {{1}} para você. Abra o programa ou escreva aqui.",
        ),
    ],
    settings: [
        ("theme", "Tema"),
        ("language", "Idioma"),
        ("letters", "Letras"),
        ("background", "Fundo"),
        ("mode", "Modo"),
        ("notices", "Aviso"),
        ("notice_text", "Texto nos avisos"),
        ("quiet", "Silêncio"),
        ("manner", "Jeito de falar"),
        ("answer_length", "Tamanho das respostas"),
        ("calls_me", "Como chamar você"),
        ("routine", "Rotina"),
        ("routine_time", "Hora"),
        ("routine_days", "Dias"),
        ("routine_bot", "Bot"),
        ("automation", "Automação"),
        ("automation_bot", "Bot"),
        ("pin", "Fixar"),
        ("place", "Ordem"),
        ("silence", "Silêncio"),
        ("routine_skip", "Rotina"),
        ("new_bot", "Novo bot"),
        ("bot_name", "Nome"),
        ("bot_model", "Qual responde"),
        ("bot_effort", "Cuidado ao responder"),
        ("bot_tools", "O que pode usar"),
        ("service", "Serviço"),
        ("account_in_use", "Conta em uso"),
        ("limit_month", "Limite do mês"),
        ("limit_day", "Limite do dia"),
        ("kept_part", "Guardado para você"),
        ("reserve_bot", "Bot de reserva"),
        ("moves", "Passa para"),
    ],
    values: [
        ("on", "ligado"),
        ("off", "desligado"),
        ("removed", "apagado"),
        ("light", "claro"),
        ("dark", "escuro"),
        ("system", "do aparelho"),
        ("normal", "normal"),
        ("large", "grandes"),
        ("larger", "maiores"),
        ("simple", "simples"),
        ("complete", "completo"),
        ("direct", "direto"),
        ("close", "próximo"),
        ("formal", "formal"),
        ("last", "por último"),
    ],
    ahead: "Antes de ",
    days: ["seg", "ter", "qua", "qui", "sex", "sáb", "dom"],
};

const EN: Words = Words {
    request: "Is waiting for your permission",
    answered: "Answered",
    failed: "Could not answer",
    routine_failed: "The routine failed",
    watch_stopped: "The monitored site did not respond. It will be checked less often.",
    out_of_usual: "Something is out of the usual",
    moved: ["fell to", "rose to", "is now at", "changed"],
    was: "It was",
    automation_off: "The automation was turned off: one of its bots or folders is gone",
    no_access: "Stopped: you no longer use one of its bots",
    not_sent: "The scheduled message was not sent: no bot is there to answer. \
        Its text is kept.",
    visitor_waits: "A visitor of the site wants to talk to a person.",
    sign_in_ended: "Ended your sign-in. Sign in again in the Store.",
    open_there: "Open the Store on the computer of the server and connect this service.",
    allow_awake: "In the settings, on the computer of the server, allow it to stay awake.",
    flow: [
        "A step is late",
        "The first item is ready for you to see",
        "The list is done",
        "Arrived by the form",
    ],
    too_often: "The automation was turned off: it ran too many times in an hour",
    leaving: [
        "old conversation leaves in 7 days",
        "old conversations leave in 7 days",
    ],
    certificate_ending: [
        "A digital certificate expires in less than 30 days.",
        "A digital certificate expires in less than 7 days.",
    ],
    near_limit: "The team already spent 80% of the limit of the month",
    limit_reached: "The limit of the month is over. Nobody starts another answer.",
    disk_filling: "The disk is nearly full. See in Settings what can be cleaned.",
    care_stuck: "Looking after itself could not free space. Check Settings.",
    update_waiting: "A new version has waited for 7 nights, as the server was in use. \
        Update in Settings when you can.",
    away_from_to: ["The server was away from", "to"],
    why_out: [
        "It was turned off.",
        "It restarted.",
        "The memory ran out.",
        "The power went out.",
        "The program stopped without warning.",
    ],
    memory_filling: [
        "The memory is nearly full. What takes most of it: the bots at work.",
        "The memory is nearly full. What takes most of it: the browser of the bots.",
        "The memory is nearly full. What takes most of it: the voice.",
        "The memory is nearly full. What takes most of it: this program.",
        "The memory is nearly full. What takes most of it: other programs of the machine.",
        "The memory of the server is nearly full.",
    ],
    tool_kept: "The new version failed its trial. The one before goes on.",
    copies_agreed: [
        "Now keeps the backups of this server.",
        "Its backups are now kept on this server.",
    ],
    answer_reported: "An answer of a bot was reported. See it in Settings.",
    told_apart: "Answered only to you",
    stand_asked: "Asks you to answer requests while away",
    standing: "Has a request waiting for your answer",
    person_leaving: "Erases the account in 7 days. What was shared with the house passes to the owner.",
    asks_to_join: "Requested access by your link",
    came_in: "Now has access",
    handed_in: "Submitted a part for your approval",
    person_at_limit: "Reached the monthly limit. Raise it?",
    allow: "Allow once",
    refuse: "Refuse",
    allowed: "Allowed",
    refused: "Refused",
    expired: "The request expired",
    already_answered: "This request was already answered",
    too_long: "The request is too long to show here. Answer it on the screen.",
    tied: "Connected. Notices arrive here.",
    tied_as: ["Connected to the account of ", ". Notices arrive here."],
    tie_number: ["To link this chat, tap ", " in anarchy."],
    no_conversation: "There is no conversation to take this message yet.",
    bots_paused: "The bots are paused. Your message is kept and answered when they are back.",
    reminder: "Reminder",
    calling: "Is calling you",
    another_may_pretend: "A lock this computer did not ask for was made: someone may pretend to \
        be it. Turn off “From outside” in Settings. The address stops leading here, and at home \
        it goes on working.",
    at_the_door: "Is that you coming in?",
    copy_asked: "Asks for the backup kept here. Confirm only if the request is yours.",
    got_in: "Got into this computer. If it was not you, remove the device in Settings.",
    was_due: "It was due ",
    time: "%b %-d, %H:%M",
    done: "Done",
    in_an_hour: "In 1 hour",
    tomorrow: "Tomorrow",
    noted: "Noted",
    already_moved: "This already changed",
    gave_up: [
        "The routine failed three times and was turned off: the account signed out. Sign in and turn it on.",
        "The routine failed three times and was turned off: the limit of the service ran out. Turn it on when it is back.",
        "The routine failed three times and was turned off: the service was overloaded. Turn it on later.",
        "The routine failed three times and was turned off: the conversation grew too long. Ask for a new one each time.",
        "The routine failed three times and was turned off. The conversation says why.",
    ],
    call: CallWords {
        needed: "Needs you to sign in to a site. Open the browser and sign in.",
        enter: "Sign in to",
        refused: "the site refused the password kept. Sign in through the browser and save the \
            right password in Settings.",
        code: "the site asks for a sign-in code. Open the browser and type the code.",
        code_refused: "the site refused the sign-in code. Open the browser and sign in.",
        two_codes: "more than one code came by e-mail. Open the browser and type the right one.",
        no_code: "the code did not arrive by e-mail. Open the browser and sign in.",
    },
    note: NoteWords {
        from: "A note from",
        to: "Note to",
        someone: "A note",
        create: "Create the note",
        add_to: "Add to the note",
    },
    away: "You have not been around. Keep the routines on?",
    away_title: "Keep the routines on?",
    away_question: "There has been no access for a while. Keep the routines on? With no answer in 7 days, they will be paused. Reminders continue.",
    held: [
        "1 notice waited for the quiet hours to end",
        "notices waited for the quiet hours to end",
    ],
    read_only: "You can read notices here, but not send messages nor answer requests.",
    begins_anew: "Your next message starts a new conversation.",
    sent_a_file: "I sent a file.",
    cannot_hear: "I cannot hear this audio here yet. Please type it.",
    file_too_big: "This file is too large.",
    file_not_taken: "This file could not be received.",
    file_not_sent: "This file could not be sent here:",
    nothing_listed: "There is nothing left on the lists.",
    listed: "What is left. Press to mark.",
    all_marked: "All marked.",
    needs_you: "This needs you at the screen.",
    code_first: "To allow it, answer with the code the program shows, on Home.",
    code_wrong: "Wrong code. Tries left:",
    code_over: "That code no longer counts. Ask for another in the program, on Home.",
    code_right: "Done.",
    long_wait: [
        "Something is waiting for you",
        "is waiting for your answer about",
        "Open the program to answer.",
    ],
    proof: "Tick the box and the work goes on.",
    wait_for_you: "things are waiting for you",
    sorts: [
        ["ticking a box", "ticking {n} boxes"],
        ["a step in the browser", "{n} steps in the browser"],
        ["signing in on a site", "signing in on {n} sites"],
        ["a payment", "{n} payments"],
        ["saying where you are", "saying where you are"],
        ["a yes", "{n} answers"],
    ],
    and: "and",
    nothing_waits: "Nothing else waits for you.",
    unread: "Still unread",
    trial: "This is a test notice.",
    paid: ["I paid", "At", ", at", "Left for today:"],
    open_the_program: "Open the program to go on.",
    pick: "See options",
    spoken: "answer.wav",
    forwarded: "A message someone else wrote, which I forwarded. It is to read, not a request of mine.",
    template_language: "en_US",
    templates: [
        (
            REQUEST_TEMPLATE,
            "The bot {{1}} is waiting for your permission. Reply “see” to see the request here.",
        ),
        (
            NOTICE_TEMPLATE,
            "There is news from {{1}} for you. Open the program or write here.",
        ),
    ],
    settings: [
        ("theme", "Theme"),
        ("language", "Language"),
        ("letters", "Letters"),
        ("background", "Background"),
        ("mode", "Mode"),
        ("notices", "Notice"),
        ("notice_text", "Text in notices"),
        ("quiet", "Quiet hours"),
        ("manner", "Way of talking"),
        ("answer_length", "Length of answers"),
        ("calls_me", "What to call you"),
        ("routine", "Routine"),
        ("routine_time", "Time"),
        ("routine_days", "Days"),
        ("routine_bot", "Bot"),
        ("automation", "Automation"),
        ("automation_bot", "Bot"),
        ("pin", "Pin"),
        ("place", "Order"),
        ("silence", "Silence"),
        ("routine_skip", "Routine"),
        ("new_bot", "New bot"),
        ("bot_name", "Name"),
        ("bot_model", "Who answers"),
        ("bot_effort", "Care in answering"),
        ("bot_tools", "What it may use"),
        ("service", "Service"),
        ("account_in_use", "Account in use"),
        ("limit_month", "Month's limit"),
        ("limit_day", "Day's limit"),
        ("kept_part", "Kept for you"),
        ("reserve_bot", "Bot in reserve"),
        ("moves", "Moves to"),
    ],
    values: [
        ("on", "on"),
        ("off", "off"),
        ("removed", "deleted"),
        ("light", "light"),
        ("dark", "dark"),
        ("system", "as the device"),
        ("normal", "normal"),
        ("large", "large"),
        ("larger", "larger"),
        ("simple", "simple"),
        ("complete", "complete"),
        ("direct", "direct"),
        ("close", "close"),
        ("formal", "formal"),
        ("last", "last"),
    ],
    ahead: "Ahead of ",
    days: ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
};

/// An amount of a currency, as it is read.
pub(crate) fn money(currency: &str, cents: i64, language: Language) -> String {
    let currency = currency.to_owned();
    money_of(&Price { cents, currency }, language)
}

/// What is told of a payment made without asking: the sum on its own line, then what and where.
pub(super) fn paid(language: Language, receipt: &Receipt) -> String {
    let [paid, at, what_at, left] = of(language).paid;
    let amount = |cents| money(&receipt.currency, cents, language);
    let bought = match receipt.what.is_empty() {
        true => format!("{at} {}", receipt.site),
        false => format!("{}{what_at} {}", receipt.what, receipt.site),
    };
    format!(
        "{paid} {}\n{bought}. {left} {}",
        amount(receipt.cents),
        amount(receipt.left)
    )
}

pub(super) const fn of(language: Language) -> &'static Words {
    match language {
        Language::Pt => &PT,
        Language::Es => &es::ES,
        Language::En => &EN,
    }
}
