//! What can be changed by talking to the main bot: one table of the settings, the change made by
//! the function the screen calls, and how it is undone.

mod apply;
mod bots;
mod cards;
mod device;
mod placing;
mod quieter;
mod services;
mod several;
mod tools;

use anarchy_store::{BrowserId, PersonId, ProjectId, Role};

pub use cards::{Card, CardEnd, Deed, House, HouseState};
pub(crate) use device::Devices;
pub use device::Look;
pub(crate) use tools::{AdjustRequest, Adjuster, CHANGE, adjusting_tools, brings_outside};

use crate::{Core, CoreError, Event, Inner, now};

/// What happens when a change is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Level {
    /// Done at once when a person asked, and can be undone.
    Now,
    /// Shown before and after, and done on a yes.
    Shown,
    /// Only the person does it, on the screen: the bot opens the place.
    Screen,
    /// The bot prepares it, and one touch of the person under the answer does it.
    Card,
}

macro_rules! settings {
    ($($variant:ident = $key:literal),+ $(,)?) => {
        /// One thing that can be asked to change.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Setting {
            $($variant,)+
        }

        impl Setting {
            pub(crate) const ALL: &'static [Self] = &[$(Self::$variant,)+];

            /// How it is named to the model and kept.
            pub(crate) fn key(self) -> &'static str {
                match self {
                    $(Self::$variant => $key,)+
                }
            }
        }
    };
}

settings! {
    Theme = "theme",
    Language = "language",
    Letters = "letters",
    Background = "background",
    Mode = "mode",
    Notices = "notices",
    NoticeText = "notice_text",
    Quiet = "quiet",
    Manner = "manner",
    Length = "answer_length",
    CallsMe = "calls_me",
    Routine = "routine",
    RoutineTime = "routine_time",
    RoutineDays = "routine_days",
    RoutineBot = "routine_bot",
    Automation = "automation",
    AutomationBot = "automation_bot",
    Flow = "flow",
    Keys = "keys",
    Accounts = "accounts",
    MailAccount = "mail_account",
    People = "people",
    Terminal = "terminal",
    Autonomy = "autonomy",
    Export = "export",
    Providers = "providers",
    Connectors = "connectors",
    Models = "models",
    Pin = "pin",
    Place = "place",
    TimeZone = "time_zone",
    AtOnce = "bots_at_once",
    PlanFirst = "plan_first",
    Learns = "learns",
    Outside = "outside_content",
    Program = "program",
    Restart = "restart",
    Running = "running",
    BotDefaults = "bot_defaults",
    Pause = "pause",
    Hide = "hide",
    Silence = "silence",
    RoutineSkip = "routine_skip",
    NewBot = "new_bot",
    BotName = "bot_name",
    BotModel = "bot_model",
    BotEffort = "bot_effort",
    BotTools = "bot_tools",
    Service = "service",
    AccountInUse = "account_in_use",
    LimitMonth = "limit_month",
    LimitDay = "limit_day",
    KeptPart = "kept_part",
    Reserve = "reserve_bot",
    Shortcuts = "shortcuts",
    Listed = "listed",
    Ticked = "ticked",
    Reminded = "reminded",
    RoadTime = "road_time",
    RoutineModel = "routine_model",
    RoutineLimit = "routine_limit",
    RoutineMissed = "routine_missed",
    RoutineWindow = "routine_window",
    RoutinePerDay = "routine_per_day",
    RoutineRemember = "routine_remember",
    RoutineBots = "routine_bots",
    Server = "server",
    Update = "update",
    CopyNow = "copy_now",
    FreeSpace = "free_space",
    Repair = "repair",
    Install = "install",
    Vps = "vps",
    VpsRestart = "vps_restart",
    VpsCopy = "vps_copy",
}

/// What a setting is, for the tools and for the roles.
struct Row {
    level: Level,
    /// The least who may change it, as on the screen.
    role: Role,
    /// Of the browser it was asked in, and of no other.
    device: bool,
    /// The values it takes, told to the model.
    takes: &'static str,
    /// Words it is found by, in both languages.
    words: &'static str,
}

const fn row(level: Level, role: Role, takes: &'static str, words: &'static str) -> Row {
    Row {
        level,
        role,
        device: false,
        takes,
        words,
    }
}

const fn on_screen(words: &'static str) -> Row {
    row(Level::Screen, Role::Viewer, "", words)
}

impl Setting {
    /// Changes something of a routine, which is looked for by its name.
    fn of_a_routine(self) -> bool {
        matches!(
            self,
            Self::Routine
                | Self::RoutineTime
                | Self::RoutineDays
                | Self::RoutineBot
                | Self::RoutineModel
                | Self::RoutineLimit
                | Self::RoutineMissed
                | Self::RoutineWindow
                | Self::RoutinePerDay
                | Self::RoutineRemember
                | Self::RoutineBots
        )
    }

    /// Without a wildcard, so that a new one does not build until someone decides what it is.
    fn row(self) -> Row {
        use Level::{Card, Now, Shown};
        use Role::{Member, Owner, Viewer};
        let device = |takes, words| Row {
            device: true,
            ..row(Now, Viewer, takes, words)
        };
        match self {
            Self::Theme => device(
                "light|dark|system",
                "tema theme escuro claro dark light cor",
            ),
            Self::Language => device(
                "pt|en|es",
                "idioma language português english inglês español espanhol spanish",
            ),
            Self::Letters => device(
                "normal|large|larger",
                "letra letras fonte texto font letters size tamanho",
            ),
            Self::Background => row(
                Now,
                Viewer,
                "garden|sea|mountains|city|space|balls|balloons|photo|off",
                "fundo do menu background wallpaper papel parede cenário jardim mar serra cidade \
                 espaço balões foto garden sea mountains city space balloons",
            ),
            Self::Mode => row(Now, Viewer, "simple|complete", "modo mode simples completo"),
            Self::Notices => row(
                Now,
                Owner,
                "on|off; which: push|telegram|whatsapp|slack|discord . \
                 requests|answers|routines|spending|reminders",
                "aviso avisos notificação notificações notice notification telegram whatsapp \
                 slack discord",
            ),
            Self::NoticeText => row(Now, Owner, "on|off", "aviso texto notice text notificação"),
            Self::Quiet => row(
                Now,
                Viewer,
                "HH:MM-HH:MM|off",
                "silêncio quiet não perturbe aviso noite horário",
            ),
            Self::Manner => row(
                Now,
                Owner,
                "direct|close|formal",
                "jeito falar manner tone formal direto",
            ),
            Self::Length => row(
                Now,
                Owner,
                "short|medium|complete",
                "resposta tamanho length answers curto longo",
            ),
            Self::CallsMe => row(Now, Owner, "a name", "chamar nome apelido call name"),
            Self::Routine => row(
                Shown,
                Member,
                "on|off|removed",
                "rotina rotinas routine pausar ligar apagar",
            ),
            Self::RoutineTime => row(Shown, Member, "HH:MM", "rotina hora horário routine time"),
            Self::RoutineDays => row(
                Shown,
                Member,
                "days 1-7, Monday is 1: 1,3,5",
                "rotina dias routine days",
            ),
            Self::RoutineBot => row(Shown, Member, "bot name", "rotina bot routine"),
            Self::Automation => row(
                Shown,
                Member,
                "on|off|removed",
                "automação automações automation pausar ligar apagar",
            ),
            Self::AutomationBot => row(Shown, Member, "bot name", "automação bot automation"),
            Self::Flow => row(
                Shown,
                Member,
                "paused|on|removed; paused: nothing begins it by itself",
                "fluxo fluxos flow pausar continuar apagar pause resume",
            ),
            Self::Pin => row(
                Now,
                Viewer,
                "on|off; which: name of a bot or group",
                "fixar fixa fixado desafixar topo pin unpin bot grupo group canal channel",
            ),
            Self::Place => row(
                Now,
                Viewer,
                "before <name>|last; which: name of a bot or group, or app of the menu",
                "ordem lugar mover antes subir descer order move menu app bot grupo group canal channel",
            ),
            Self::Keys => on_screen("chave chaves senha senhas key password segredo"),
            Self::Accounts => on_screen("conta contas entrar login account sign"),
            Self::MailAccount => on_screen("e-mail email correio mail senha conta"),
            Self::People => on_screen("pessoa pessoas convite papel people invite role"),
            Self::Terminal => on_screen("terminal comando command"),
            Self::Autonomy => on_screen("permissão sozinho fazer autonomy permission allow"),
            Self::Export => on_screen("exportar backup cópia export"),
            Self::Providers => on_screen("provedor provedores serviço provider"),
            Self::Connectors => on_screen("conector conectores app connector"),
            Self::Models => on_screen("modelo modelos model"),
            Self::TimeZone => row(
                Now,
                Viewer,
                "a zone as America/Sao_Paulo|auto",
                "fuso horário time zone timezone cidade city",
            ),
            Self::AtOnce => row(
                Now,
                Owner,
                "1-16|auto",
                "quantos ao mesmo tempo ritmo simultâneo bots at once pace parallel",
            ),
            Self::PlanFirst => row(
                Now,
                Owner,
                "on|off",
                "plano antes trabalho longo aprovar plan before approve",
            ),
            Self::Learns => row(Now, Owner, "on|off", "aprender sozinho propor learn itself"),
            Self::Outside => on_screen("foto fotos link links fora imagem pictures outside"),
            Self::Program => on_screen(
                "programa sozinho dormir acordado sono suspender computador sleep awake \
                 suspend computer",
            ),
            Self::Restart => row(Card, Owner, "now", "reiniciar restart servidor server"),
            Self::Server => row(
                Now,
                Owner,
                "",
                "servidor server como está estado status versão cópia backup espaço livre disco \
                 disk contas limites accounts limits",
            ),
            Self::Update => row(
                Card,
                Owner,
                "now",
                "atualizar atualização versão programa update upgrade version",
            ),
            Self::CopyNow => row(Card, Owner, "now", "cópia copiar backup agora copy"),
            Self::FreeSpace => row(
                Card,
                Owner,
                "now",
                "liberar espaço limpar disco cheio free space clean disk full",
            ),
            Self::Repair => row(
                Card,
                Owner,
                "now",
                "consertar conserto arrumar problema repair fix broken",
            ),
            Self::Install => row(
                Card,
                Owner,
                "video (join, cut, convert video and audio)|documents (convert documents)|downloads \
                 (save a video of a site)",
                "instalar programa falta vídeo áudio documento baixar converter install program \
                 missing video audio document download convert",
            ),
            Self::Vps => row(
                Now,
                Owner,
                "",
                "vps máquina hostinger provedor vence vencimento machine provider expires",
            ),
            Self::VpsRestart => row(
                Card,
                Owner,
                "now; which: machine",
                "vps máquina reiniciar hostinger machine restart",
            ),
            Self::VpsCopy => row(
                Card,
                Owner,
                "now; which: machine",
                "vps máquina cópia copiar hostinger machine snapshot",
            ),
            Self::Running => on_screen("rodando segundo plano parar background running stop"),
            Self::BotDefaults => on_screen("padrão todos bots default every"),
            Self::Pause => row(
                Now,
                Member,
                "on|off; which: name of a bot, or all. on lasts until tomorrow 7:00",
                "pausar pausa retomar parar bot pause resume",
            ),
            Self::Hide => row(
                Now,
                Viewer,
                "on|off; which: name of a bot",
                "esconder escondido mostrar lista bot hide hidden show list",
            ),
            Self::Silence => row(
                Now,
                Viewer,
                "until:YYYY-MM-DD|off",
                "silêncio férias até dia silence vacation until mute",
            ),
            Self::RoutineSkip => row(
                Now,
                Member,
                "until:YYYY-MM-DD|off; which: routine name, or all",
                "rotina rotinas pausar até férias routine pause until vacation",
            ),
            Self::NewBot => row(
                Shown,
                Member,
                "name of the new bot; which: what it is for",
                "criar novo bot make create new",
            ),
            Self::BotName => row(
                Now,
                Member,
                "new name; which: bot",
                "bot renomear nome rename name",
            ),
            Self::BotModel => row(
                Shown,
                Member,
                "opus|sonnet|haiku|a Codex model|<service> <model>; which: bot",
                "bot modelo model trocar change",
            ),
            Self::BotEffort => row(
                Shown,
                Member,
                "default|low|medium|high|xhigh|max, or ultracode|ultra|persistent only when \
                 asked by name (they spend much more); which: bot",
                "bot esforço pensar rápido cuidadoso máximo effort think fast careful max",
            ),
            Self::BotTools => row(
                Shown,
                Member,
                "files|commands|web|browser|calendar|mail:on|off; which: bot. on: only on screen",
                "bot ferramentas tools arquivos files web agenda email",
            ),
            Self::Service => row(
                Shown,
                Owner,
                "on|off; which: Claude, Codex, a service, a tool or an account",
                "provedor conta serviço desligar ligar desativar ativar provider account codex claude",
            ),
            Self::AccountInUse => row(
                Shown,
                Owner,
                "account name; which: Claude or Codex",
                "conta em uso trocar account in use switch",
            ),
            Self::LimitMonth => row(
                Now,
                Owner,
                "US dollars|off",
                "gasto limite mês dinheiro spending limit month budget",
            ),
            Self::LimitDay => row(
                Now,
                Owner,
                "US dollars|off",
                "gasto limite dia dinheiro spending limit day budget",
            ),
            Self::KeptPart => row(
                Now,
                Owner,
                "0-100, percent of each usage limit kept for the person",
                "gasto limite reserva guardar para mim kept reserve part",
            ),
            Self::Reserve => row(
                Shown,
                Owner,
                "opus|sonnet|haiku|a Codex model|<service> <model>|off",
                "bot reserva quando falha provedor spare reserve fallback",
            ),
            Self::Shortcuts => row(
                Now,
                Owner,
                "on|off",
                "sem ia pedidos simples atalho shortcuts simple asks without",
            ),
            Self::Listed | Self::Ticked | Self::Reminded => row(Now, Member, "", ""),
            Self::RoadTime => row(
                Now,
                Viewer,
                "1-240 minutes|off",
                "caminho deslocamento trajeto trânsito agenda compromissos road travel minutos minutes",
            ),
            Self::RoutineModel => row(
                Shown,
                Member,
                "opus|sonnet|haiku|a Codex model|<service> <model>|bot; which: routine name",
                "rotina modelo model routine trocar change",
            ),
            Self::RoutineLimit => row(
                Shown,
                Member,
                "1-600 minutes; which: routine name",
                "rotina tempo máximo demora passar routine time limit timeout longer",
            ),
            Self::RoutineMissed => row(
                Shown,
                Member,
                "run lost while the server was off: default (under 6 h)|always|recent (under \
                 2 h)|skip; which: routine name",
                "rotina perdida desligado voltar pular routine missed offline",
            ),
            Self::RoutineWindow => row(
                Shown,
                Member,
                "HH:MM-HH:MM|off, of one that repeats every so long; which: routine name",
                "rotina entre horas janela das até routine between hours window",
            ),
            Self::RoutinePerDay => row(
                Shown,
                Member,
                "most runs a day, 1-100|off; which: routine name",
                "rotina máximo vezes por dia routine most runs per day limit",
            ),
            Self::RoutineRemember => row(
                Shown,
                Member,
                "on|off: tells only what changed since the last time; which: routine name",
                "rotina lembrar mudou novidade routine remember changed",
            ),
            Self::RoutineBots => row(
                Shown,
                Member,
                "its bots, up to 6: Lia,Nina; which: routine name",
                "rotina vários bots routine several bots",
            ),
        }
    }

    /// The least who may change it.
    #[must_use]
    pub fn role(self) -> Role {
        self.row().role
    }

    pub(crate) fn of_device(self) -> bool {
        self.row().device
    }

    /// What changing it to this takes.
    pub(crate) fn level(self, to: &str) -> Level {
        match (self, to) {
            // Pausing is done at once.
            (Self::Routine | Self::Automation, "off") => Level::Now,
            // A tool more is a power more: it is given on the screen.
            (Self::BotTools, to) if to.ends_with(":on") => Level::Screen,
            // Working without showing the plan first is looser.
            (Self::PlanFirst, "off") => Level::Shown,
            // Work that was held starts again.
            (Self::Pause, "off") => Level::Shown,
            _ => self.row().level,
        }
    }

    /// Not asked for by talking: only what a sure form of asking did, so that it can be undone.
    pub(crate) fn internal(self) -> bool {
        matches!(self, Self::Listed | Self::Ticked | Self::Reminded)
    }

    /// What changing it from a value to another takes: spending less is done at once, and more
    /// waits for the yes of the owner.
    pub(crate) fn level_from(self, before: &str, to: &str) -> Level {
        let amount = |value: &str| value.parse::<f64>().ok();
        match self {
            Self::LimitMonth | Self::LimitDay => match (amount(before), amount(to)) {
                (None, Some(_)) => Level::Now,
                (Some(before), Some(to)) if to <= before => Level::Now,
                _ => Level::Shown,
            },
            // Keeping more for the person leaves less to the bots.
            Self::KeptPart => match (amount(before), amount(to)) {
                (Some(before), Some(to)) if to >= before => Level::Now,
                _ => Level::Shown,
            },
            _ => self.level(to),
        }
    }

    pub(crate) fn parse(key: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|one| one.key() == key.trim())
    }
}

/// Whose settings are being changed, from where.
#[derive(Debug, Clone)]
pub(crate) struct Of {
    pub(crate) person: PersonId,
    /// Where the routines and flows are.
    pub(crate) project: ProjectId,
    /// Which browser the settings of the device are of.
    pub(crate) browser: Option<BrowserId>,
}

impl Inner {
    /// What a person may do, as it stands now.
    pub(crate) async fn role_of(&self, person: &PersonId) -> Result<Role, CoreError> {
        if *person == PersonId::owner() {
            return Ok(Role::Owner);
        }
        let (people, _) = self.store.people(now()).await?;
        let found = people.into_iter().find(|one| one.id == *person);
        found
            .map(|one| one.role)
            .ok_or(CoreError::Invalid("this person is no longer in"))
    }
}

impl Core {
    /// Gives back what a change of a bot found. Returns what it is now when someone changed it
    /// since, and then nothing is done.
    ///
    /// # Errors
    ///
    /// Fails when there is no such change of this person, their role does not reach it, or the
    /// value of before cannot be given back.
    pub async fn undo_adjustment(
        &self,
        by: PersonId,
        id: String,
    ) -> Result<Option<String>, CoreError> {
        let inner = &self.inner;
        let adjusted = inner.store.adjustment(id.clone()).await?;
        let shown = &adjusted.shown;
        if by != adjusted.person && by != PersonId::owner() {
            return Err(CoreError::Invalid("this change is of someone else"));
        }
        let many = (shown.setting == several::MANY).then_some(Setting::Silence);
        let (Some(setting), Some(before), Some(after)) = (
            many.or_else(|| Setting::parse(&shown.setting)),
            shown.before.as_deref(),
            shown.after.as_deref(),
        ) else {
            return Err(CoreError::Invalid("there is nothing to undo here"));
        };
        if inner.role_of(&by).await? < setting.role() {
            return Err(CoreError::Invalid("your role does not reach this"));
        }
        if shown.undone {
            return Ok(None);
        }
        let conversation = inner
            .store
            .conversation(adjusted.conversation_id.clone())
            .await?;
        let of = Of {
            person: adjusted.person.clone(),
            project: conversation.project_id,
            browser: adjusted.browser.clone(),
        };
        let kept = adjusted.kept.as_ref();
        if shown.setting == several::MANY {
            if let Some(since) = inner.undo_several(&of, kept).await? {
                return Ok(Some(since));
            }
        } else {
            let target = adjusted.target.as_deref();
            let now_is = inner.current(setting, &of, target).await?.value;
            if now_is != after {
                return Ok(Some(now_is));
            }
            if let Some(event) = inner.set(setting, &of, target, before, kept).await? {
                inner.tell(event);
            }
        }
        inner.store.undone_adjustment(id, now()).await?;
        let mut shown = adjusted.shown;
        shown.undone = true;
        inner.tell(Event::Adjusted {
            conversation_id: adjusted.conversation_id,
            message_id: adjusted.message_id,
            adjustment: shown,
        });
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pausing_is_done_at_once_and_turning_on_is_shown() {
        for setting in [Setting::Routine, Setting::Automation] {
            assert_eq!(setting.level("off"), Level::Now);
            assert_eq!(setting.level("on"), Level::Shown);
            assert_eq!(setting.level("removed"), Level::Shown);
        }
        for to in ["paused", "removed"] {
            assert_eq!(Setting::Flow.level(to), Level::Shown);
        }
        assert_eq!(Setting::PlanFirst.level("on"), Level::Now);
        assert_eq!(Setting::PlanFirst.level("off"), Level::Shown);
    }

    #[test]
    fn spending_less_is_done_at_once_and_more_is_shown() {
        let limit = Setting::LimitMonth;
        assert_eq!(limit.level_from("off", "50"), Level::Now);
        assert_eq!(limit.level_from("100", "50"), Level::Now);
        assert_eq!(limit.level_from("50", "100"), Level::Shown);
        assert_eq!(limit.level_from("50", "off"), Level::Shown);
        assert_eq!(Setting::KeptPart.level_from("10", "40"), Level::Now);
        assert_eq!(Setting::KeptPart.level_from("40", "10"), Level::Shown);
        assert_eq!(Setting::BotTools.level("web:on"), Level::Screen);
        assert_eq!(Setting::BotTools.level("web:off"), Level::Shown);
    }

    /// Nothing of the server is done by the bot: each one waits for a touch, whatever the value.
    #[test]
    fn what_is_of_the_server_waits_for_one_touch_and_is_of_the_owner() {
        for setting in [
            Setting::Restart,
            Setting::Update,
            Setting::CopyNow,
            Setting::FreeSpace,
            Setting::Repair,
            Setting::Install,
            Setting::VpsRestart,
            Setting::VpsCopy,
        ] {
            assert_eq!(setting.level("now"), Level::Card, "{setting:?}");
            assert_eq!(setting.role(), Role::Owner, "{setting:?}");
            assert!(Deed::of(setting).is_some(), "{setting:?}");
        }
        for setting in [Setting::Server, Setting::Vps] {
            assert_eq!(setting.role(), Role::Owner);
        }
    }

    #[test]
    fn every_setting_is_found_by_its_key_and_what_is_secret_is_only_on_the_screen() {
        for &setting in Setting::ALL {
            assert_eq!(Setting::parse(setting.key()), Some(setting));
        }
        for setting in [
            Setting::Keys,
            Setting::Accounts,
            Setting::People,
            Setting::Terminal,
            Setting::Autonomy,
            Setting::Export,
            Setting::Providers,
            Setting::Connectors,
            Setting::Models,
            Setting::Outside,
            Setting::Program,
            Setting::Running,
            Setting::BotDefaults,
        ] {
            assert_eq!(setting.level("anything"), Level::Screen, "{setting:?}");
        }
    }
}
