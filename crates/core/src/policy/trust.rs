//! What the person chose of a bot on top of its level: how far it goes in each area, the sites it
//! opens and what it does with each app. One more input of the same judgement, where the stricter
//! wins; only "does it" opens what would be asked, and never for a bot that only reads or always
//! asks.

use std::path::Path;

use anarchy_browser::allows_site;
use anarchy_engine::{Action, Deed, Needs, SiteDeed};
use anarchy_store::{AgentId, Area, Autonomy, ConnectorId, Level, Reach, ServiceLevel, Trust};

use super::{READS_ONLY, Verdict, apps, is_harmless};
use crate::toolbox;

/// Words of commands that remove, move, overwrite or talk to another machine.
const RISKY: [&str; 20] = [
    "rm",
    "rmdir",
    "del",
    "remove-item",
    "mv",
    "move",
    "dd",
    "truncate",
    "curl",
    "wget",
    "ssh",
    "scp",
    "rsync",
    "nc",
    "push",
    "chmod",
    "chown",
    "kill",
    "sudo",
    "invoke-webrequest",
];
const ONLY_LOOKS: &str = "The person lets you only look here: change nothing. Tell them what you \
    would do.";
const NOT_THIS_SITE: &str = "The person lets you open only some sites, and this is not one of \
    them. Do not try to reach it another way: say what you need.";
const NOT_WITH_THIS_APP: &str = "The person does not let you do this with this app. Do not try \
    another way: say what you need.";

/// A tool of a connected app.
#[derive(Clone, Copy)]
pub(crate) struct AppTool<'a> {
    pub(crate) id: &'a ConnectorId,
    /// The name of the app.
    pub(crate) app: &'a str,
    /// The name of the tool there.
    pub(crate) tool: &'a str,
    /// The service marks it as only reading.
    pub(crate) reads: bool,
    /// Money may leave by it.
    pub(crate) pays: bool,
}

/// A use of a tool, with what tells what it is about.
pub(crate) struct Doing<'a> {
    /// The name it is offered by.
    pub(crate) tool: &'a str,
    pub(crate) action: &'a Action,
    pub(crate) app: Option<AppTool<'a>>,
    /// What the app says that tool costs.
    pub(crate) charges: Option<&'a str>,
    pub(crate) folder: &'a Path,
    /// An address the server itself goes on to look at, which the action does not tell.
    pub(crate) watched: Option<&'a str>,
}

impl Doing<'_> {
    /// Whether it may leave something other than it was.
    pub(crate) fn changes(&self) -> bool {
        match self.action {
            Action::Read { .. }
            | Action::Search { .. }
            | Action::WebSearch { .. }
            | Action::Lookup { .. } => false,
            Action::Own { .. } => !toolbox::only_reads(self.tool),
            Action::Browser { deed, .. } => deed.changes(),
            _ => true,
        }
    }

    /// A command that only tells what is in the folder, though it is a command.
    fn only_tells(&self) -> bool {
        matches!(self.action, Action::Command { command, cwd, escalated: false }
            if is_harmless(self.folder, cwd.as_deref().unwrap_or("."), command))
    }

    /// What is kept of it once done: what reaches an app or a site and leaves no record of its
    /// own.
    pub(crate) fn deed(&self) -> Option<(&'static str, String)> {
        match self.action {
            Action::Connector { connector, tool } if apps::needed(tool) != Reach::Reads => {
                Some(("app", format!("{connector} · {tool}")))
            }
            Action::Browser {
                needs: Needs::Sends | Needs::Confirm | Needs::Person,
                deed,
                at,
                ..
            } if deed.changes() => Some(("site", at.clone())),
            Action::Site { site, .. } => Some(("site", site.clone())),
            _ => None,
        }
    }

    /// Whether it is worth a second look when it goes ahead without a yes: what reaches further
    /// than the folder, or takes something away.
    pub(crate) fn risky(&self) -> bool {
        match self.action {
            Action::Connector { .. } => self
                .app
                .is_none_or(|app| apps::needed(app.tool) != Reach::Reads),
            Action::Browser { needs, .. } => {
                matches!(needs, Needs::Sends | Needs::Confirm | Needs::Person)
            }
            Action::Outside { .. } | Action::Site { .. } => true,
            Action::Command { command, .. } => command
                .split(|c: char| !c.is_alphanumeric() && c != '-' && c != '>')
                .any(|word| RISKY.contains(&word.to_ascii_lowercase().as_str())),
            _ => false,
        }
    }

    /// Whether money may leave by it: that is asked at every level, each time.
    pub(crate) fn pays(&self) -> bool {
        matches!(
            self.action,
            Action::Browser {
                needs: Needs::Person,
                ..
            } | Action::Site {
                deed: SiteDeed::Pay,
                ..
            }
        ) || !matches!(self.action, Action::Lookup { .. }) && self.app.is_some_and(|app| app.pays)
    }

    /// The leaves of the person by which this use goes by itself, as the list of what may be done
    /// without asking names them.
    pub(crate) fn leaves(&self, agent: &AgentId, autonomy: Autonomy, trust: &Trust) -> Vec<String> {
        let agent = agent.as_str();
        let mut keys = Vec::new();
        if autonomy == Autonomy::Act {
            keys.push(format!("bot:{agent}"));
        }
        for area in self.areas() {
            if trust.areas.get(&area) == Some(&Level::Does) {
                keys.push(format!("area:{agent}:{}", area.as_str()));
            }
        }
        if let Some(app) = self.app {
            if trust.services.get(app.id) == Some(&ServiceLevel::Does) {
                keys.push(format!("app:{agent}:{}", app.id));
            }
            let marked = trust.spends.get(app.id);
            if marked.and_then(|tools| tools.get(app.tool)) == Some(&false) {
                keys.push(format!("spend:{agent}:{}:{}", app.id, app.tool));
            }
        }
        keys
    }

    /// Whether it spends credits, as the person marked the tool for this bot, or else as the app
    /// or its name says.
    pub(crate) fn spends(&self, trust: &Trust) -> bool {
        let Some(app) = self.app else {
            return false;
        };
        let marked = trust.spends.get(app.id);
        let marked = marked.and_then(|tools| tools.get(app.tool));
        marked.copied().unwrap_or_else(|| {
            self.charges.is_some()
                || !matches!(self.action, Action::Lookup { .. }) && apps::spends(app.tool)
        })
    }

    /// The least its app must be allowed. What only looks is known to, whatever its name says.
    fn needed(&self, tool: &str) -> Reach {
        match self.action {
            Action::Lookup { .. } => Reach::Reads,
            _ => apps::needed(tool),
        }
    }

    /// The areas it is of. More than one when it cannot be told which, and then the strictest
    /// choice counts.
    fn areas(&self) -> Vec<Area> {
        if let Some(app) = self.app {
            return apps::areas(app.app, app.tool).collect();
        }
        match self.action {
            Action::Write { .. } => vec![Area::Files],
            Action::Command { .. } if !self.only_tells() => vec![Area::Files],
            // What is sent by a page may be a message or a purchase.
            Action::Browser {
                needs: Needs::Sends | Needs::Confirm | Needs::Person,
                ..
            } => vec![Area::Messages, Area::Purchases],
            Action::Site {
                deed: SiteDeed::Pay,
                ..
            } => vec![Area::Purchases],
            _ if self.tool.starts_with("calendar_") => vec![Area::Calendar],
            _ if self.tool.starts_with("mail_") => vec![Area::Mail],
            _ => Vec::new(),
        }
    }

    /// Whether it only leaves something ready, which the person then sees.
    fn prepares(&self) -> bool {
        match self.action {
            Action::Browser { needs, .. } => matches!(needs, Needs::Nothing | Needs::NewSite),
            Action::Outside { .. } => false,
            _ => self.tool == "mail_draft",
        }
    }

    /// Whether "does it" lets it go by itself. What leaves the folder, what a command does, and
    /// what only the person does stay as they were.
    fn may_go_alone(&self) -> bool {
        match self.action {
            Action::Outside { .. } => {
                self.tool.starts_with("calendar_") || self.tool.starts_with("mail_")
            }
            Action::Browser { needs, .. } => *needs == Needs::Sends,
            Action::Connector { .. } => true,
            _ => false,
        }
    }

    fn address(&self) -> Option<&str> {
        match self.action {
            Action::Fetch { url } => Some(url),
            Action::SecretRequest { line, .. } => line.split(' ').nth(1),
            Action::Browser {
                deed: Deed::Open,
                at,
                ..
            } => Some(at),
            Action::Site { site, .. } => Some(site),
            _ => self.watched,
        }
    }
}

/// The verdict once what was chosen of the bot, and of every bot that asked it for this, counts:
/// the strictest of them, so that nothing is widened by asking a teammate.
pub(crate) fn trusted_by_all(
    verdict: Verdict,
    autonomy: Autonomy,
    trusts: &[Trust],
    doing: &Doing<'_>,
) -> Verdict {
    let verdict = leveled(verdict, autonomy, trusts, doing);
    trusts
        .iter()
        .map(|trust| trusted(verdict, autonomy, trust, doing))
        .reduce(stricter)
        .unwrap_or(verdict)
}

/// What the level chosen for this app says. The one of the bot itself, which comes first, stands
/// for the level of the bot; those of whoever asked it only narrow.
fn leveled(verdict: Verdict, autonomy: Autonomy, trusts: &[Trust], doing: &Doing<'_>) -> Verdict {
    let Some(app) = doing.app else {
        return verdict;
    };
    let mut chosen = trusts.iter().map(|trust| {
        let level = trust.services.get(app.id);
        level.map(|&level| at_level(level, autonomy, app.reads))
    });
    let own = chosen.next().flatten().unwrap_or(verdict);
    chosen.flatten().fold(own, stricter)
}

/// Reading goes at every level. Changing needs a bot that changes things, and never goes by
/// itself for one that always asks.
fn at_level(level: ServiceLevel, autonomy: Autonomy, reads: bool) -> Verdict {
    match level {
        _ if reads => match autonomy {
            Autonomy::Careful => Verdict::Ask,
            _ => Verdict::Allow,
        },
        ServiceLevel::Reads => Verdict::Refuse(NOT_WITH_THIS_APP),
        _ if autonomy == Autonomy::Read => Verdict::Refuse(READS_ONLY),
        ServiceLevel::Does if autonomy != Autonomy::Careful => Verdict::Allow,
        ServiceLevel::Does | ServiceLevel::Asks => Verdict::Ask,
    }
}

fn stricter(one: Verdict, other: Verdict) -> Verdict {
    match (one, other) {
        (Verdict::Refuse(why), _) | (_, Verdict::Refuse(why)) => Verdict::Refuse(why),
        (Verdict::Ask, _) | (_, Verdict::Ask) => Verdict::Ask,
        _ => Verdict::Allow,
    }
}

/// The sites every one of them opens. `None` when none of them is kept to some.
pub(crate) fn kept_to(trusts: &[Trust]) -> Option<Vec<String>> {
    trusts
        .iter()
        .filter_map(|trust| trust.sites.clone())
        .reduce(|one, other| {
            let within =
                |sites: &[String], site: &String| allows_site(sites, &format!("https://{site}/"));
            let mut both: Vec<_> = one
                .iter()
                .filter(|site| within(&other, site))
                .chain(other.iter().filter(|site| within(&one, site)))
                .cloned()
                .collect();
            both.sort();
            both.dedup();
            both
        })
}

/// The verdict of the level of a bot, once what was chosen of it counts too.
fn trusted(verdict: Verdict, autonomy: Autonomy, trust: &Trust, doing: &Doing<'_>) -> Verdict {
    if matches!(verdict, Verdict::Refuse(_)) {
        return verdict;
    }
    if let (Some(sites), Some(url)) = (&trust.sites, doing.address())
        && !allows_site(sites, url)
    {
        return Verdict::Refuse(NOT_THIS_SITE);
    }
    if let Some(app) = doing.app
        && doing.needed(app.tool) > trust.apps.get(app.id).copied().unwrap_or(Reach::All)
    {
        return Verdict::Refuse(NOT_WITH_THIS_APP);
    }
    // Credits are asked for below the level that goes ahead, whatever else was let.
    let spends = autonomy != Autonomy::Act && doing.spends(trust);
    if !doing.changes() {
        return if spends { Verdict::Ask } else { verdict };
    }
    let areas = doing.areas();
    let level = areas
        .iter()
        .filter_map(|area| trust.areas.get(area).copied())
        .min();
    // What was let go as something else may still be a purchase, and nothing was said of those.
    let may_buy = areas.contains(&Area::Purchases) && !trust.areas.contains_key(&Area::Purchases);
    let mut verdict = match level {
        Some(Level::Looks) => return Verdict::Refuse(ONLY_LOOKS),
        Some(Level::Prepares) if !doing.prepares() => Verdict::Ask,
        Some(Level::Does)
            if !may_buy
                && matches!(autonomy, Autonomy::Ask | Autonomy::Act)
                && doing.may_go_alone() =>
        {
            Verdict::Allow
        }
        _ => verdict,
    };
    let always_asks = autonomy == Autonomy::Careful && !doing.only_tells();
    if doing.pays() || always_asks || spends {
        verdict = Verdict::Ask;
    }
    verdict
}

#[cfg(test)]
mod tests {
    use anarchy_engine::SiteAsk;
    use anarchy_store::Level::{Does, Looks, Prepares};

    use super::*;

    const LEVELS: [Autonomy; 4] = [
        Autonomy::Read,
        Autonomy::Careful,
        Autonomy::Ask,
        Autonomy::Act,
    ];
    const YES: Verdict = Verdict::Allow;
    const ASK: Verdict = Verdict::Ask;
    const NO: Verdict = Verdict::Refuse("");

    /// A use of one of the engine's or our own tools.
    fn doing<'a>(tool: &'a str, action: &'a Action) -> Doing<'a> {
        Doing {
            tool,
            action,
            app: None,
            charges: None,
            folder: Path::new("/nowhere"),
            watched: None,
        }
    }

    /// What is judged of a use at each level, with what was chosen of one area or of none. The
    /// verdict of the level alone is the one of `judge`, given here.
    fn judged(
        tool: &str,
        action: &Action,
        base: [Verdict; 4],
        chosen: Option<(Area, Level)>,
    ) -> [Verdict; 4] {
        let trust = Trust {
            areas: chosen.into_iter().collect(),
            ..Trust::default()
        };
        let doing = doing(tool, action);
        std::array::from_fn(|at| match trusted(base[at], LEVELS[at], &trust, &doing) {
            Verdict::Refuse(_) => NO,
            other => other,
        })
    }

    fn browser(needs: Needs) -> Action {
        Action::Browser {
            deed: Deed::Click,
            on: String::new(),
            at: "https://loja.example/".to_owned(),
            needs,
            last: None,
        }
    }

    /// An area and a use of it, with the verdicts of the four levels before and after one of the
    /// three levels of the area is chosen.
    type Case<'a> = (Area, &'a str, &'a Action, [Verdict; 4], [[Verdict; 4]; 3]);

    #[test]
    fn each_area_at_each_level_against_each_kind_of_use() {
        let outside = Action::Outside {
            shown: "x".to_owned(),
        };
        let write = Action::Write {
            paths: vec!["a.txt".to_owned()],
        };
        let own = Action::Own {
            about: String::new(),
        };
        // What leaves is asked at every level that changes anything.
        let leaves = [NO, ASK, ASK, ASK];
        let cases: [Case<'_>; 6] = [
            (
                Area::Calendar,
                "calendar_put",
                &outside,
                leaves,
                [[NO; 4], [NO, ASK, ASK, ASK], [NO, ASK, YES, YES]],
            ),
            (
                Area::Mail,
                "mail_send",
                &outside,
                leaves,
                [[NO; 4], [NO, ASK, ASK, ASK], [NO, ASK, YES, YES]],
            ),
            (
                Area::Mail,
                "mail_sort",
                &own,
                [YES; 4],
                [[NO; 4], [ASK; 4], [YES, ASK, YES, YES]],
            ),
            (
                Area::Mail,
                "mail_draft",
                &own,
                [YES; 4],
                [[NO; 4], [YES, ASK, YES, YES], [YES, ASK, YES, YES]],
            ),
            (
                Area::Files,
                "Write",
                &write,
                [NO, YES, YES, YES],
                [[NO; 4], [NO, ASK, ASK, ASK], [NO, ASK, YES, YES]],
            ),
            (
                Area::Purchases,
                "browser_click",
                &browser(Needs::Sends),
                [NO, ASK, ASK, YES],
                [[NO; 4], [NO, ASK, ASK, ASK], [NO, ASK, YES, YES]],
            ),
        ];
        for (area, tool, action, base, after) in cases {
            let unset = judged(tool, action, base, None);
            // Nothing changes until the person chooses, but for one that always asks.
            assert_eq!(unset[0], base[0], "{tool}");
            assert_eq!(unset[1], if base[1] == NO { NO } else { ASK }, "{tool}");
            assert_eq!(unset[2..], base[2..], "{tool}");
            for (level, wanted) in [Looks, Prepares, Does].into_iter().zip(after) {
                let found = judged(tool, action, base, Some((area, level)));
                assert_eq!(found, wanted, "{tool} {level:?}");
            }
        }
    }

    #[test]
    fn money_is_asked_at_every_level_and_reading_changes_with_none() {
        let pay = browser(Needs::Person);
        let base = [NO, ASK, ASK, ASK];
        let found = judged("browser_click", &pay, base, Some((Area::Purchases, Does)));
        assert_eq!(found, base);
        let read = Action::Own {
            about: String::new(),
        };
        let found = judged("mail_read", &read, [YES; 4], Some((Area::Mail, Looks)));
        assert_eq!(found, [YES; 4]);
        // The strictest of what it may be counts.
        let found = judged(
            "browser_click",
            &browser(Needs::Sends),
            [NO, ASK, ASK, YES],
            Some((Area::Messages, Looks)),
        );
        assert_eq!(found, [NO; 4]);
    }

    #[test]
    fn what_may_be_a_purchase_goes_alone_only_when_purchases_do() {
        let sends = browser(Needs::Sends);
        let doing = doing("browser_click", &sends);
        let by = |areas: &[(Area, Level)]| {
            let trust = Trust {
                areas: areas.iter().copied().collect(),
                ..Trust::default()
            };
            trusted(ASK, Autonomy::Ask, &trust, &doing)
        };
        assert_eq!(by(&[(Area::Messages, Does)]), ASK);
        assert_eq!(by(&[(Area::Messages, Does), (Area::Purchases, Does)]), YES);
        let one_prepares = [(Area::Messages, Does), (Area::Purchases, Prepares)];
        assert_eq!(by(&one_prepares), ASK);
    }

    #[test]
    fn a_site_and_an_app_are_kept_to_whatever_the_level() {
        let id = ConnectorId::random();
        let trust = Trust {
            sites: Some(vec!["banco.example".to_owned()]),
            apps: [(id.clone(), Reach::Changes)].into_iter().collect(),
            ..Trust::default()
        };
        let allowed = |tool: &str, action: &Action| {
            let app = matches!(action, Action::Connector { .. }).then(|| app_tool(&id, tool));
            let doing = Doing {
                app,
                ..doing(tool, action)
            };
            !matches!(
                trusted(YES, Autonomy::Act, &trust, &doing),
                Verdict::Refuse(_)
            )
        };
        let fetch = |url: &str| Action::Fetch {
            url: url.to_owned(),
        };
        let request = |line: &str| Action::SecretRequest {
            line: line.to_owned(),
            written: String::new(),
        };
        let app = Action::Connector {
            connector: "Loja".to_owned(),
            tool: String::new(),
        };
        assert!(allowed("WebFetch", &fetch("https://banco.example/a")));
        assert!(!allowed("WebFetch", &fetch("https://outro.example/")));
        assert!(allowed("request", &request("GET https://banco.example/")));
        assert!(!allowed("request", &request("GET https://outro.example/")));
        let card = Action::Outside {
            shown: String::new(),
        };
        let watch = Doing {
            watched: Some("https://outro.example/preco"),
            ..doing("watch_start", &card)
        };
        assert!(matches!(
            trusted(YES, Autonomy::Act, &trust, &watch),
            Verdict::Refuse(_)
        ));
        assert!(allowed("list_items", &app));
        assert!(allowed("create_item", &app));
        assert!(!allowed("delete_item", &app));
        assert!(!allowed("contacts", &app));
    }

    fn app_tool<'a>(id: &'a ConnectorId, tool: &'a str) -> AppTool<'a> {
        AppTool {
            id,
            app: "Loja",
            tool,
            reads: tool.starts_with("list_"),
            pays: apps::pays(tool, false),
        }
    }

    #[test]
    fn the_level_chosen_for_an_app_says_what_the_bot_does_with_it() {
        let id = ConnectorId::random();
        let action = Action::Connector {
            connector: "Loja".to_owned(),
            tool: String::new(),
        };
        let judged = |tool: &str, level, autonomy| {
            let trust = Trust {
                services: [(id.clone(), level)].into_iter().collect(),
                ..Trust::default()
            };
            let doing = Doing {
                app: Some(app_tool(&id, tool)),
                ..doing(tool, &action)
            };
            let before = match autonomy {
                Autonomy::Read => NO,
                Autonomy::Act => YES,
                _ => ASK,
            };
            match trusted_by_all(before, autonomy, &[trust], &doing) {
                Verdict::Refuse(_) => NO,
                verdict => verdict,
            }
        };
        use ServiceLevel::{Asks, Does as Free, Reads};
        for autonomy in [Autonomy::Read, Autonomy::Ask, Autonomy::Act] {
            assert_eq!(judged("list_items", Reads, autonomy), YES);
            assert_eq!(judged("create_item", Reads, autonomy), NO);
        }
        assert_eq!(judged("create_item", Asks, Autonomy::Act), ASK);
        assert_eq!(judged("create_item", Free, Autonomy::Ask), YES);
        assert_eq!(judged("create_item", Free, Autonomy::Careful), ASK);
        assert_eq!(judged("create_item", Free, Autonomy::Read), NO);
        // A name that reads without the mark of the service is not taken at its word.
        assert_eq!(judged("search_items", Reads, Autonomy::Act), NO);
        for tool in ["pay_invoice", "create_refund", "transfer_money", "buy_now"] {
            for autonomy in [Autonomy::Ask, Autonomy::Act] {
                assert_eq!(judged(tool, Free, autonomy), ASK, "{tool}");
            }
        }
    }

    #[test]
    fn a_teammate_with_a_wider_level_for_an_app_widens_nothing() {
        let id = ConnectorId::random();
        let action = Action::Connector {
            connector: "Loja".to_owned(),
            tool: String::new(),
        };
        let doing = Doing {
            app: Some(app_tool(&id, "create_item")),
            ..doing("create_item", &action)
        };
        let chosen = |level| Trust {
            services: [(id.clone(), level)].into_iter().collect(),
            ..Trust::default()
        };
        let by_all = |trusts: &[Trust]| trusted_by_all(ASK, Autonomy::Ask, trusts, &doing);
        assert_eq!(by_all(&[Trust::default(), chosen(ServiceLevel::Does)]), ASK);
        assert_eq!(by_all(&[chosen(ServiceLevel::Does), Trust::default()]), YES);
        assert_eq!(
            by_all(&[chosen(ServiceLevel::Does), chosen(ServiceLevel::Asks)]),
            ASK
        );
    }

    #[test]
    fn paying_on_a_site_is_asked_each_time_and_a_bot_kept_to_sites_writes_only_there() {
        let pay = Action::Site {
            deed: SiteDeed::Pay,
            site: "https://loja.example".to_owned(),
            ask: SiteAsk::Form,
            amount: None,
            bill: None,
        };
        let doing = doing("site_pay", &pay);
        assert!(doing.pays());
        let chosen = |level| Trust {
            areas: [(Area::Purchases, level)].into(),
            ..Trust::default()
        };
        assert_eq!(trusted(ASK, Autonomy::Act, &chosen(Does), &doing), ASK);
        let elsewhere = Trust {
            sites: Some(vec!["banco.example".to_owned()]),
            ..Trust::default()
        };
        for trust in [chosen(Looks), elsewhere] {
            let verdict = trusted(ASK, Autonomy::Act, &trust, &doing);
            assert!(matches!(verdict, Verdict::Refuse(_)), "{verdict:?}");
        }
    }

    #[test]
    fn asking_a_teammate_widens_nothing() {
        let write = Action::Write {
            paths: vec!["a.txt".to_owned()],
        };
        let doing = doing("Write", &write);
        let kept = |level| Trust {
            areas: [(Area::Files, level)].into(),
            ..Trust::default()
        };
        let by_all = |trusts: &[Trust]| trusted_by_all(YES, Autonomy::Act, trusts, &doing);
        assert_eq!(by_all(&[Trust::default(), kept(Does)]), YES);
        assert_eq!(by_all(&[kept(Does), kept(Prepares)]), ASK);
        assert!(matches!(
            by_all(&[Trust::default(), kept(Looks)]),
            Verdict::Refuse(_)
        ));
    }

    #[test]
    fn the_sites_are_those_every_one_opens() {
        let sites = |names: &[&str]| Trust {
            sites: Some(names.iter().map(|&name| name.to_owned()).collect()),
            ..Trust::default()
        };
        assert_eq!(kept_to(&[Trust::default()]), None);
        let both = [
            sites(&["example.com", "shop.test"]),
            Trust::default(),
            sites(&["mail.example.com", "other.test"]),
        ];
        assert_eq!(kept_to(&both), Some(vec!["mail.example.com".to_owned()]));
    }
}
