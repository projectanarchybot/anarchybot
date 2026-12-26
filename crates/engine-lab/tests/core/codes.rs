//! Signing in to a site every day without the person, codes included, against a shop and a mailbox
//! of ours: what is written, what is never written, and when the person is called.

use std::{fs, sync::Arc, time::Duration};

use anarchy_core::{PutPassword, Secret};
use anarchy_store::{Answer, PersonId, SitePasswordId, StepKind, TurnState, When};
use anyhow::{Context, Result, ensure};
use engine_lab::{FakeMail, FakeShop, Then};
use serde_json::json;
use tokio::time::timeout;

use super::{
    mail::{account, message},
    routines::{kept, plan, save},
    *,
};

/// How long a code by e-mail is waited for here.
const CODE_WAIT: Duration = Duration::from_secs(4);
/// How long a turn waits for the person here before it lets go.
const GIVE_UP: Duration = Duration::from_secs(2);
/// A sign-in waits for the page, and for a step of the clock or for the e-mail.
const LONG: Duration = Duration::from_secs(90);
const DAY: i64 = 24 * 60 * 60 * 1000;
/// Seconds each code of the application lasts here. The shop takes a code for at least this long,
/// less how far ahead its clock is, after it is written: room for a loaded machine, as Windows on
/// GitHub, to send it.
const PERIOD: u64 = 10;
const APP: Then = Then::App {
    period: PERIOD,
    ahead: 0,
};
/// The code the shop sends by e-mail.
const CODE: &str = "482913";

/// The key as the whole address of the square code, which says how the shop makes its codes.
fn address() -> String {
    format!(
        "otpauth://totp/Loja:ana?secret={}&algorithm=SHA256&period={PERIOD}",
        FakeShop::KEY
    )
}

/// A bot with a browser, and a shop it is to sign in to.
struct Day {
    team: Team,
    nina: AgentId,
    shop: FakeShop,
    id: SitePasswordId,
}

/// How one sign-in ended.
struct Went {
    said: String,
    /// What the person was asked, when they were.
    call: Option<Approval>,
}

impl Went {
    /// That it went in without asking anything of anyone.
    fn inside(&self) -> Result<()> {
        ensure!(self.call.is_none(), "asked: {:?}", self.call);
        ensure!(self.said.contains("Welcome, inside"), "{}", self.said);
        Ok(())
    }

    /// That the person was called to sign in, for this.
    fn called(&self, why: &str) -> Result<&Approval> {
        let call = self.call.as_ref();
        let call = call.with_context(|| format!("nobody was called: {}", self.said))?;
        ensure!(call.kind == StepKind::Handover, "{call:?}");
        let reason = call.reason.as_deref().unwrap_or_default();
        ensure!(
            reason.starts_with("Entrar em http://localhost:"),
            "{reason}"
        );
        ensure!(reason.contains(why), "{reason}");
        Ok(call)
    }
}

/// A message of the shop, or of who passes for it, with a code.
fn mail_of(sender: &str, code: &str) -> String {
    message(sender, "Seu código", "", &format!("Seu código é {code}."))
}

/// A mailbox, and a shop that sends it these messages once the password is taken.
async fn mailed(messages: Vec<String>) -> Result<(Arc<FakeMail>, Then)> {
    let mail = Arc::new(FakeMail::start().await?);
    let then = Then::Mail {
        mail: Arc::clone(&mail),
        messages,
        code: CODE.to_owned(),
    };
    Ok((mail, then))
}

/// The uses of one sign-in: the page is opened and the bot asked to sign in.
fn signing_in(page: &str) -> String {
    let open = json!({"url": page});
    format!("all tool browser_open {open} && tool site_sign_in {{}}")
}

/// What came of a turn, once its answer closed.
async fn ended(team: &Team, events: &mut Receiver<Event>, id: &ConversationId) -> Result<Went> {
    let mut call = None;
    timeout(LONG, async {
        loop {
            match events.recv().await? {
                Event::Approval {
                    conversation_id,
                    approval,
                    ..
                } if conversation_id == *id && approval.answer.is_none() => {
                    call = Some(approval);
                }
                Event::Closed {
                    conversation_id, ..
                } if conversation_id == *id => return anyhow::Ok(()),
                _ => {}
            }
        }
    })
    .await
    .context("the answer did not end")??;
    let said = last_text(team, id).await?;
    Ok(Went { said, call })
}

impl Day {
    /// The shop, with `password` kept for it for the bot.
    async fn start(then: Then, password: &str, key: Option<&str>, by_mail: bool) -> Result<Self> {
        let (team, nina) = browsing_team(|settings| {
            settings.code_wait = CODE_WAIT;
            settings.approval_wait = GIVE_UP;
        })
        .await?;
        let shop = FakeShop::start(&team.folder(), then).await?;
        let day = Self {
            team,
            nina,
            shop,
            id: SitePasswordId::random(),
        };
        day.save(password, key, by_mail).await?;
        Ok(day)
    }

    /// The password of the shop as it is kept, with nothing of it changed.
    fn entry(&self) -> PutPassword {
        PutPassword {
            id: self.id.clone(),
            site: self.shop.site().to_owned(),
            user: FakeShop::USER.to_owned(),
            password: None,
            agent_ids: vec![self.nina.clone()],
            code_key: None,
            by_mail: None,
            ask_each: None,
        }
    }

    /// The person saves the password of the shop.
    async fn save(&self, password: &str, key: Option<&str>, by_mail: bool) -> Result<()> {
        self.put(PutPassword {
            password: Some(Secret::new(password.to_owned())),
            code_key: key.map(|key| Secret::new(key.to_owned())),
            by_mail: Some(by_mail),
            ..self.entry()
        })
        .await
    }

    async fn put(&self, put: PutPassword) -> Result<()> {
        let core = &self.team.core;
        Ok(core.put_site_password(PersonId::owner(), put).await?)
    }

    async fn connect(&self, mail: &FakeMail) -> Result<()> {
        let new = account(mail, FakeMail::PASSWORD);
        let core = &self.team.core;
        Ok(core.add_mail_account(PersonId::owner(), new).await?)
    }

    async fn run(&self, uses: &str) -> Result<Went> {
        let mut events = self.team.core.watch();
        let id = self.team.converse(&[&self.nina], uses).await?;
        ended(&self.team, &mut events, &id).await
    }

    async fn sign_in(&self) -> Result<Went> {
        self.run(&signing_in(&self.shop.sign_in_page())).await
    }

    /// That nothing kept of the codes is in what was said, nor in the database in the clear.
    fn says_nothing_of(&self, went: &Went, values: &[&str]) -> Result<()> {
        let mut kept = fs::read(self.team.database())?;
        let mut log = self.team.database().into_os_string();
        log.push("-wal");
        kept.extend(fs::read(log).unwrap_or_default());
        let kept = String::from_utf8_lossy(&kept);
        for value in values {
            ensure!(
                !went.said.contains(value),
                "{value} was said: {}",
                went.said
            );
            ensure!(!kept.contains(value), "{value} is in the database");
        }
        Ok(())
    }
}

#[tokio::test]
async fn every_day_the_code_of_the_application_is_written_and_never_twice() -> Result<()> {
    let day = Day::start(APP, FakeShop::PASSWORD, Some(&address()), false).await?;

    let first = day.sign_in().await?;
    let second = day.sign_in().await?;

    first.inside()?;
    second.inside()?;
    let codes = day.shop.codes();
    ensure!(codes.len() == 2 && codes[0] != codes[1], "{codes:?}");
    day.says_nothing_of(&first, &[FakeShop::KEY, &codes[0]])?;
    day.says_nothing_of(&second, &[FakeShop::KEY, &codes[1]])
}

#[tokio::test]
async fn a_code_refused_once_is_tried_in_the_next_step_and_twice_calls_the_person() -> Result<()> {
    // The clock of the shop is a little ahead too.
    let off = Then::App {
        period: PERIOD,
        ahead: 5,
    };
    let day = Day::start(off, FakeShop::PASSWORD, Some(&address()), false).await?;
    day.shop.refuse_codes(1);

    day.sign_in().await?.inside()?;
    let codes = day.shop.codes();
    ensure!(codes.len() == 2 && codes[0] != codes[1], "{codes:?}");

    day.shop.refuse_codes(2);
    day.sign_in().await?.called("recusou o código")?;
    assert_eq!(day.shop.codes().len(), 4);
    Ok(())
}

#[tokio::test]
async fn a_code_is_written_only_right_after_the_password() -> Result<()> {
    let day = Day::start(APP, FakeShop::PASSWORD, Some(&address()), false).await?;
    let page = format!("{}/code", day.shop.site());

    let went = day.run(&signing_in(&page)).await?;

    ensure!(
        went.said.contains("right after the password"),
        "{}",
        went.said
    );
    assert_eq!((day.shop.codes().len(), day.shop.passwords()), (0, 0));
    Ok(())
}

#[tokio::test]
async fn the_code_by_e_mail_is_only_the_new_one_of_the_site_itself() -> Result<()> {
    let (mail, then) = mailed(vec![
        mail_of("aviso@localhost.evil.test", "999999"),
        mail_of("Banco <aviso@banco.example>", "111111"),
        mail_of("Loja <aviso@localhost>", CODE),
    ])
    .await?;
    let day = Day::start(then, FakeShop::PASSWORD, None, true).await?;
    // Of a sign-in before this one.
    mail.arrives(&mail_of("aviso@localhost", "333333"));
    day.connect(&mail).await?;

    let went = day.sign_in().await?;

    went.inside()?;
    assert_eq!(day.shop.codes(), [CODE]);
    day.says_nothing_of(&went, &[CODE, "111111", "999999"])?;
    // Left as it was: not read.
    let core = &day.team.core;
    core.refresh_mail(PersonId::owner()).await?;
    let unread = core.mail_list(PersonId::owner(), None, false, true).await?;
    assert_eq!(unread.messages.len(), 4);
    Ok(())
}

#[tokio::test]
async fn a_code_that_is_not_of_the_site_calls_the_person() -> Result<()> {
    let (mail, then) = mailed(vec![
        mail_of("aviso@localhost.evil.test", CODE),
        mail_of("aviso@banco.example", CODE),
    ])
    .await?;
    let day = Day::start(then, FakeShop::PASSWORD, None, true).await?;
    mail.arrives(&mail_of("aviso@localhost", CODE));
    day.connect(&mail).await?;

    day.sign_in().await?.called("não chegou")?;

    assert_eq!(day.shop.codes(), Vec::<String>::new());
    Ok(())
}

#[tokio::test]
async fn two_codes_that_may_be_it_are_for_the_person() -> Result<()> {
    let (mail, then) = mailed(vec![
        mail_of("aviso@localhost", CODE),
        mail_of("aviso@localhost", "555555"),
    ])
    .await?;
    let day = Day::start(then, FakeShop::PASSWORD, None, true).await?;
    day.connect(&mail).await?;

    day.sign_in().await?.called("mais de um código")?;

    assert_eq!(day.shop.codes(), Vec::<String>::new());
    Ok(())
}

#[tokio::test]
async fn an_e_mail_is_not_read_for_a_code_until_the_person_turns_it_on() -> Result<()> {
    let (mail, then) = mailed(vec![mail_of("aviso@localhost", CODE)]).await?;
    let day = Day::start(then, FakeShop::PASSWORD, None, false).await?;
    day.connect(&mail).await?;

    day.sign_in().await?.called("pede um código")?;

    assert_eq!(day.shop.codes(), Vec::<String>::new());
    Ok(())
}

#[tokio::test]
async fn a_page_with_no_field_of_a_code_is_given_none() -> Result<()> {
    let mail = Arc::new(FakeMail::start().await?);
    let then = Then::NoField {
        mail: Arc::clone(&mail),
        messages: vec![mail_of("aviso@localhost", CODE)],
    };
    let day = Day::start(then, FakeShop::PASSWORD, None, true).await?;
    day.connect(&mail).await?;

    let went = day.sign_in().await?;

    ensure!(
        went.said.contains("Type the code we sent you"),
        "{}",
        went.said
    );
    day.says_nothing_of(&went, &[CODE])?;
    assert_eq!(day.shop.codes(), Vec::<String>::new());
    Ok(())
}

#[tokio::test]
async fn a_refused_password_is_not_written_again_until_the_person_saves_it() -> Result<()> {
    let day = Day::start(Then::Nothing, "senha-antiga", None, false).await?;
    let uses = signing_in(&day.shop.sign_in_page());
    let routine = plan(&day.nina, &uses, When::Call);
    save(&day.team, &routine).await?;
    let mut events = day.team.core.watch();
    day.team
        .core
        .run_routine(routine.id.clone(), PersonId::owner())
        .await?;
    let conversation = kept(&day.team).await?.conversation_id;
    let conversation = conversation.context("no conversation")?;

    let went = ended(&day.team, &mut events, &conversation).await?;
    let call = went.called("recusou a senha")?;
    ensure!(
        call.expires_at > anarchy_core::now() + 6 * DAY,
        "it does not stay open: {call:?}"
    );
    // The run waits for the person, which is no failure of the routine.
    let waiting = |state: &ActivityState| matches!(state, ActivityState::Waiting { .. });
    until_state(&mut events, &conversation, &day.nina, waiting).await?;
    let runs = kept(&day.team).await?.runs;
    assert_eq!(runs.first().map(|run| run.status), Some(TurnState::Waiting));

    // While the person has not come, they are not called again.
    let again = day.sign_in().await?;
    ensure!(again.call.is_none(), "{:?}", again.call);
    ensure!(again.said.contains("already asked"), "{}", again.said);

    // Come and gone without saving another, the password is still not tried.
    day.team
        .core
        .answer(call.id.clone(), Answer::Refuse)
        .await?;
    day.sign_in().await?.called("recusou a senha")?;
    assert_eq!(day.shop.passwords(), 1);

    day.save(FakeShop::PASSWORD, None, false).await?;
    day.sign_in().await?.inside()?;
    assert_eq!(day.shop.passwords(), 2);
    Ok(())
}

/// Catches a password that asks for a yes written without one, a yes given for good, and a use
/// that is not told in its row.
#[tokio::test]
async fn a_password_that_asks_is_written_only_after_a_yes() -> Result<()> {
    let day = Day::start(Then::Nothing, FakeShop::PASSWORD, None, false).await?;
    day.put(PutPassword {
        ask_each: Some(true),
        ..day.entry()
    })
    .await?;
    let uses = signing_in(&day.shop.sign_in_page());
    let core = &day.team.core;

    for (answer, written) in [(Answer::Refuse, 0), (Answer::Once, 1)] {
        let mut events = core.watch();
        let id = day.team.converse(&[&day.nina], &uses).await?;
        let asked = next_request(&mut events).await?.context("not asked")?;
        ensure!(asked.kind == StepKind::Password, "{asked:?}");
        ensure!(core.answer(asked.id.clone(), Answer::Always).await.is_err());
        assert_eq!(day.shop.passwords(), 0);
        core.answer(asked.id, answer).await?;
        ended(&day.team, &mut events, &id).await?;
        assert_eq!(day.shop.passwords(), written);
    }

    let kept = core.kept_for_pages(PersonId::owner()).await?;
    let used = kept.sites.first().and_then(|one| one.used.as_ref());
    let used = used.context("no use told")?;
    ensure!(used.bot.as_deref() == Some("Nina"), "{used:?}");
    Ok(())
}
