//! Duplicating a bot, taking one or several as a file and receiving what a file brings.

use std::collections::BTreeMap;

use anarchy_store::{
    Agent, AgentId, Arrival, Arriving, Automation, AutomationId, AutomationPlan, Autonomy, Color,
    Condition, FlowStep, MAIL_FROM, PersonId, Profile, ProjectId, Routine, RoutineId, RoutinePlan,
    Rules, Shape, SkillDraft, SkillId, Teamwork, Tools, When,
};
use anarchy_tools::{Scrubber, text::clean};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use jiff::civil::Date;
use serde::Serialize;

use crate::{
    Core, CoreError, Event, READY_BOTS, Shelf,
    automations::checked_event,
    botfile::{
        ARRIVES_ASKING, BotFile, BotSource, FileAutomation, FileBot, FileData, FileProblem,
        FileRoutine, FileSkill, FileStep, Opened, Warnings, fits, open,
    },
    checked,
    flows::checked_steps,
    now, routines, skills,
};

/// What goes along with a bot besides its name, face and way of talking.
#[derive(Debug, Clone, Copy)]
pub struct Along {
    pub skills: bool,
    /// Routines and automations.
    pub tasks: bool,
}

/// The file of the bots asked for, and how much of each thing they have. `name` is of the first.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BotDownload {
    pub name: String,
    pub text: String,
    pub skills: usize,
    pub tasks: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSkill {
    pub name: String,
    pub about: String,
    pub text: String,
    /// The names of the files it comes with.
    pub files: Vec<String>,
}

/// A routine or an automation, as it is read before it is accepted.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownTask {
    pub name: String,
    /// The times of a routine.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<When>,
    /// What sets an automation off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event: Option<String>,
    pub tasks: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownBot {
    pub name: String,
    pub role: String,
    pub shape: Shape,
    pub color: Color,
    /// The way of talking, whole.
    pub way: String,
    pub skills: Vec<ShownSkill>,
    pub routines: Vec<ShownTask>,
    pub automations: Vec<ShownTask>,
}

/// What the chosen files bring, whole, and nothing of it kept yet.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BotsRead {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<FileProblem>,
    pub bots: Vec<ShownBot>,
    /// Skills of nobody.
    pub skills: Vec<ShownSkill>,
    pub memories: String,
    /// What the files have that this program does not know and leaves out.
    pub ignored: Vec<String>,
    #[serde(flatten)]
    pub warnings: Warnings,
}

/// The bots and skills the person chose, counted over the bots first and then the loose skills.
#[derive(Debug, Clone)]
pub struct Accepted {
    pub sources: Vec<BotSource>,
    pub chosen: Vec<usize>,
    /// The id of the first bot, so that asking again after a lost answer is harmless.
    pub agent_id: AgentId,
    /// The ready thing this is, by its key: its first bot arrives able to do what is said of it
    /// there. A file of anybody else names none.
    pub ready: Option<String>,
}

impl Core {
    /// The file of one or several bots, with what `person` has of them.
    ///
    /// # Errors
    ///
    /// Fails when there is no such bot, or they are more than one file brings.
    pub async fn bot_file(
        &self,
        agent_ids: Vec<AgentId>,
        along: Along,
        person: PersonId,
    ) -> Result<BotDownload, CoreError> {
        let mut agents = Vec::with_capacity(agent_ids.len());
        for agent_id in &agent_ids {
            agents.push(self.sharable(agent_id).await?);
        }
        let name = match agents.first() {
            Some(first) => first.profile.name.clone(),
            None => return Err(CoreError::Invalid("there is no such bot")),
        };
        let mut bots = self.file_bots(&agents, along, person).await?;
        let skills = bots.iter().map(|bot| bot.skills.len()).sum();
        let tasks = bots
            .iter()
            .map(|bot| bot.routines.len() + bot.automations.len())
            .sum();
        self.without_private(&mut bots).await?;
        let mut file = BotFile::new(bots);
        // What this program would not take back is not made. What the files of the skills hold
        // is not counted: it goes back apart.
        if !fits(agents.len(), file.written().len()) {
            return Err(CoreError::Invalid(TOO_MUCH));
        }
        self.fill_files(&mut file.bots).await?;
        let text = file.written();
        Ok(BotDownload {
            name,
            text,
            skills,
            tasks,
        })
    }

    /// Puts in a file to take away what the files of its skills hold, in place of their ids.
    async fn fill_files(&self, bots: &mut [FileBot]) -> Result<(), CoreError> {
        let skills = bots.iter_mut().flat_map(|bot| &mut bot.skills);
        let mut left = MOST_BYTES_OF_FILES;
        for file in skills.flat_map(|skill| &mut skill.files) {
            let Some(id) = file.id.take() else { continue };
            let data = self.inner.store.skill_file(id).await?;
            left = left
                .checked_sub(data.len())
                .ok_or(CoreError::Invalid(TOO_MUCH))?;
            file.data = STANDARD.encode(data);
        }
        Ok(())
    }

    /// Makes another bot like this one, under a name of its own. It works with what this one
    /// works with, save the accounts, and its routines and automations start off.
    ///
    /// # Errors
    ///
    /// Fails when there is no such bot or no room.
    pub async fn duplicate_bot(
        &self,
        agent_id: AgentId,
        new_id: AgentId,
        along: Along,
        project_id: ProjectId,
        person: PersonId,
    ) -> Result<(), CoreError> {
        let agent = self.sharable(&agent_id).await?;
        let agents = std::slice::from_ref(&agent);
        let bots = self.file_bots(agents, along, person.clone()).await?;
        let profile = Profile {
            tools: Tools {
                skills: Vec::new(),
                connectors: Vec::new(),
                calendar: false,
                mail: false,
                ..agent.profile.tools
            },
            ..agent.profile
        };
        let mut arrival = arriving(&bots, Vec::new(), &[new_id], |_| Ok(profile.clone()))?;
        if let Some(copy) = arrival.bots.first_mut() {
            copy.like = Some(agent_id);
        }
        self.take_in(arrival, project_id, person).await
    }

    /// Shows what files bring, whole. Nothing is kept.
    ///
    /// # Errors
    ///
    /// Fails when the program has no account to make a bot with.
    pub async fn read_bots(&self, sources: Vec<BotSource>) -> Result<BotsRead, CoreError> {
        let opened = match open(&sources) {
            Ok(opened) => opened,
            Err(problem) => return Ok(refused(problem)),
        };
        // Checked as it would be when accepted, so that what cannot be used is told now.
        let template = self.newcomer().await?;
        match self.checked_arrival(&opened, None, template).await {
            Ok(_) => Ok(shown(opened)),
            Err(CoreError::Invalid(_)) => Ok(refused(FileProblem::Invalid)),
            Err(error) => Err(error),
        }
    }

    /// Brings what was chosen, all of it or nothing. Every bot arrives able to do the least
    /// there is, and what it does without being asked arrives off.
    ///
    /// # Errors
    ///
    /// Fails when the files cannot be read or used, or there is no room.
    pub async fn accept_bots(
        &self,
        accepted: Accepted,
        project_id: ProjectId,
        person: PersonId,
    ) -> Result<(), CoreError> {
        let opened = open(&accepted.sources)
            .map_err(|_| CoreError::Invalid("this file cannot be brought"))?;
        let template = self.newcomer().await?;
        let shelf = accepted.ready.as_deref().map(shelf_of).transpose()?;
        let mut arrival = self
            .checked_arrival(&opened, Some(&accepted), template)
            .await?;
        if let Some(shelf) = shelf
            && let Some(first) = arrival.bots.first_mut()
        {
            let tools = &mut first.profile.tools;
            (tools.web, tools.files) = (shelf.web, shelf.files);
            (tools.calendar, tools.mail) = (shelf.calendar, shelf.mail);
            first.profile.autonomy = Autonomy::Ask;
        }
        self.take_in(arrival, project_id, person).await
    }

    async fn take_in(
        &self,
        arrival: Arrival,
        project_id: ProjectId,
        person: PersonId,
    ) -> Result<(), CoreError> {
        let store = &self.inner.store;
        store.take_in(arrival, project_id, person, now()).await?;
        self.inner.tell(Event::Workspace);
        self.inner.tell(Event::Skills);
        self.inner.tell(Event::Routines);
        self.inner.automations_changed();
        Ok(())
    }

    /// How a bot of a file starts: it may only read, and reaches nothing.
    async fn newcomer(&self) -> Result<Profile, CoreError> {
        let profile = self
            .assistant_profile(String::from("Bot"), Shape::Arch, Color::Orange)
            .await?;
        Ok(Profile {
            autonomy: Autonomy::Read,
            tools: Tools {
                files: false,
                commands: false,
                web: false,
                browser: false,
                calendar: false,
                mail: false,
                connectors: Vec::new(),
                skills: Vec::new(),
            },
            team: Teamwork::default(),
            limit_usd: None,
            ..profile
        })
    }

    /// What was chosen of the files, or all of it, checked as anything the person saves is.
    async fn checked_arrival(
        &self,
        opened: &Opened,
        accepted: Option<&Accepted>,
        template: Profile,
    ) -> Result<Arrival, CoreError> {
        let file = &opened.file;
        let chosen = |index: usize| accepted.is_none_or(|one| one.chosen.contains(&index));
        let ids: Vec<_> = (0..file.bots.len()).map(|_| AgentId::random()).collect();
        let loose = file.skills.iter().enumerate();
        let loose = loose
            .filter(|(index, _)| chosen(file.bots.len() + index))
            .map(|(_, skill)| skill.clone())
            .collect();
        let mut arrival = arriving(&file.bots, loose, &ids, |bot| {
            Ok(Profile {
                name: clean(&bot.name).into_owned(),
                role: clean(&bot.role).into_owned(),
                instructions: clean(&bot.instructions).into_owned(),
                shape: bot.shape,
                color: bot.color,
                ..template.clone()
            })
        })?;
        for bot in &mut arrival.bots {
            bot.profile = checked(bot.profile.clone()).await?;
        }
        // What is not chosen takes its automations along, and those that need it.
        let left: Vec<_> = ids
            .iter()
            .enumerate()
            .filter(|(index, _)| !chosen(*index))
            .map(|(_, id)| id.clone())
            .collect();
        arrival.bots.retain(|bot| !left.contains(&bot.id));
        arrival
            .automations
            .retain(|plan| plan.steps.iter().all(|step| !left.contains(&step.agent_id)));
        if let Some(accepted) = accepted
            && let Some(first) = arrival.bots.first_mut()
        {
            let id = first.id.clone();
            first.id = accepted.agent_id.clone();
            for routine in &mut first.routines {
                routine.agent_id = accepted.agent_id.clone();
            }
            let steps = arrival
                .automations
                .iter_mut()
                .flat_map(|one| &mut one.steps);
            for step in steps.filter(|step| step.agent_id == id) {
                step.agent_id = accepted.agent_id.clone();
            }
        }
        for plan in &mut arrival.automations {
            checked_event(plan)?;
            checked_steps(&mut plan.steps)?;
        }
        Ok(arrival)
    }

    async fn sharable(&self, agent_id: &AgentId) -> Result<Agent, CoreError> {
        let agent = self.inner.store.agent(agent_id.clone()).await?;
        if agent.removed {
            return Err(CoreError::Invalid("this bot was removed"));
        }
        Ok(agent)
    }

    /// What goes along with each bot. Of routines and automations, those of who asks; one that
    /// runs a flow, looks at something of this computer first, names who sends an e-mail or
    /// needs a bot that stays is left.
    async fn file_bots(
        &self,
        agents: &[Agent],
        along: Along,
        person: PersonId,
    ) -> Result<Vec<FileBot>, CoreError> {
        let store = &self.inner.store;
        let (mut routines, mut automations) = (Vec::new(), Vec::new());
        if along.tasks {
            routines = store.routines_of(person.clone()).await?;
            automations = store.automations(person).await?;
        }
        let going: Vec<_> = agents.iter().map(|agent| &agent.id).collect();
        let mut bots = Vec::with_capacity(agents.len());
        for agent in agents {
            let mut skills = Vec::new();
            if along.skills {
                for known in store.skills_of(agent.id.clone()).await? {
                    let skill = store.skill(known.id).await?;
                    skills.push(FileSkill {
                        name: skill.card.name,
                        about: skill.card.about,
                        text: skill.text,
                        icon: skill.card.icon,
                        color: skill.card.color,
                        files: skill
                            .files
                            .into_iter()
                            .map(|file| FileData {
                                name: file.name,
                                data: String::new(),
                                id: Some(file.id),
                            })
                            .collect(),
                    });
                }
            }
            let profile = &agent.profile;
            bots.push(FileBot {
                name: profile.name.clone(),
                role: profile.role.clone(),
                instructions: profile.instructions.clone(),
                shape: profile.shape,
                color: profile.color,
                skills,
                routines: routines
                    .iter()
                    .filter_map(|one| file_routine(one, &agent.id))
                    .collect(),
                automations: automations
                    .iter()
                    .filter_map(|one| file_automation(one, &agent.id, &going))
                    .collect(),
            });
        }
        Ok(bots)
    }

    /// Takes out of the texts the names of the people here, the values of the vault, the folders
    /// of this computer and the e-mail addresses, which a person may have written into them.
    async fn without_private(&self, bots: &mut [FileBot]) -> Result<(), CoreError> {
        let store = &self.inner.store;
        let (people, _) = store.people(now()).await?;
        let mut names = Vec::new();
        for person in people {
            let persona = store.persona(person.id).await?;
            names.extend([person.name, persona.calls_me]);
        }
        let mut secrets = Vec::new();
        for (id, sealed) in store.sealed_secrets().await? {
            let vault = self.inner.accounts.vault()?;
            secrets.push(vault.unseal(&format!("secret:{id}"), &sealed)?);
        }
        let mut folders: Vec<_> = store
            .projects()
            .await?
            .into_iter()
            .map(|one| one.path)
            .collect();
        for agent in store.agents().await? {
            folders.extend(agent.profile.folder);
        }
        let folders = folders.iter().map(String::as_str);
        // A folder of one letter or two would be found inside any word.
        let folders = folders.filter(|path| path.len() >= SHORTEST_FOLDER);
        let values = secrets.iter().map(|secret| secret.expose());
        let scrubber = Scrubber::new(values.chain(folders));
        let names = words_of(&names);
        let mask = store.mask();
        let hide = |text: &mut String| {
            *text = without_words(&without_addresses(&scrubber.scrub(text)), &names);
            mask.hide(text);
        };
        for bot in bots {
            hide(&mut bot.role);
            hide(&mut bot.instructions);
            for skill in &mut bot.skills {
                hide(&mut skill.name);
                hide(&mut skill.about);
                hide(&mut skill.text);
                skill.files.iter_mut().for_each(|file| hide(&mut file.name));
            }
            for routine in &mut bot.routines {
                hide(&mut routine.name);
                hide(&mut routine.task);
            }
            for automation in &mut bot.automations {
                hide(&mut automation.name);
                automation.with.values_mut().for_each(&hide);
                match &mut automation.only_if {
                    Some(Condition::Sentence { text }) => hide(text),
                    Some(Condition::Compare { value, .. }) => hide(value),
                    None => {}
                }
                automation
                    .steps
                    .iter_mut()
                    .for_each(|step| hide(&mut step.task));
            }
        }
        Ok(())
    }
}

fn shelf_of(key: &str) -> Result<Shelf, CoreError> {
    let ready = READY_BOTS.iter().find(|one| one.key == key);
    ready
        .and_then(|one| one.shelf)
        .ok_or(CoreError::Invalid("there is no such ready thing"))
}

fn file_routine(routine: &Routine, agent_id: &AgentId) -> Option<FileRoutine> {
    let plan = &routine.plan;
    let goes = plan.agent_id == *agent_id
        && plan.flow_id.is_none()
        && plan.rules.check.is_none()
        && plan.rules.watch.is_none();
    goes.then(|| FileRoutine {
        name: plan.name.clone(),
        task: plan.task.clone(),
        when: plan.when.clone(),
        zone: plan.zone.clone(),
        place: plan.place,
        until: plan.rules.until.clone(),
        only_news: plan.rules.only_news,
        missed: plan.rules.missed,
        remember: plan.rules.remember,
        per_day: plan.rules.per_day,
    })
}

/// An automation goes with the bot of its first step, and only with every bot it needs.
fn file_automation(
    automation: &Automation,
    agent_id: &AgentId,
    going: &[&AgentId],
) -> Option<FileAutomation> {
    let plan = &automation.plan;
    // A watch and a place are the person's own, as a sender is.
    let own = [MAIL_FROM, "watch", "place"];
    let names_someone = plan.with.values().any(|value| value.contains('@'))
        || own.iter().any(|name| plan.with.contains_key(*name));
    let its_own = plan
        .steps
        .first()
        .is_some_and(|step| step.agent_id == *agent_id);
    let steps = plan
        .steps
        .iter()
        .map(|step| {
            Some(FileStep {
                bot: going.iter().position(|id| **id == step.agent_id)?,
                task: step.task.clone(),
                wait: step.wait,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    (its_own && !names_someone && !automation.proposed).then(|| FileAutomation {
        name: plan.name.clone(),
        event: plan.event.clone(),
        with: plan.with.clone(),
        only_if: plan.only_if.clone(),
        missing: plan.missing,
        gather: plan.gather,
        steps,
    })
}

/// The bots of a file as they will be written, with `ids` in their order and each profile made
/// by `profile`.
fn arriving(
    bots: &[FileBot],
    loose: Vec<FileSkill>,
    ids: &[AgentId],
    profile: impl Fn(&FileBot) -> Result<Profile, CoreError>,
) -> Result<Arrival, CoreError> {
    let mut arrival = Arrival {
        skills: loose.into_iter().map(draft).collect::<Result<_, _>>()?,
        ..Arrival::default()
    };
    for (bot, id) in bots.iter().zip(ids) {
        let mut routines = Vec::new();
        for routine in &bot.routines {
            if let Some(until) = &routine.until {
                let day: Result<Date, _> = until.parse();
                day.map_err(|_| CoreError::Invalid("this day cannot be used"))?;
            }
            let plan = RoutinePlan {
                id: RoutineId::random(),
                name: clean(&routine.name).into_owned(),
                agent_id: id.clone(),
                flow_id: None,
                task: clean(&routine.task).into_owned(),
                on: false,
                when: routine.when.clone(),
                zone: routine.zone.clone(),
                place: routine.place,
                rules: Rules {
                    until: routine.until.clone(),
                    only_news: routine.only_news,
                    check: None,
                    watch: None,
                    ring: false,
                    model: None,
                    max_minutes: None,
                    also: Vec::new(),
                    missed: routine.missed,
                    remember: routine.remember,
                    per_day: routine.per_day,
                    overlap: None,
                },
            };
            routines.push(routines::checked(plan)?.0);
        }
        for automation in &bot.automations {
            let steps = automation.steps.iter().map(|step| {
                let agent_id = ids
                    .get(step.bot)
                    .ok_or(CoreError::Invalid("a step is of no bot of the file"))?;
                Ok::<_, CoreError>(FlowStep {
                    agent_id: agent_id.clone(),
                    task: clean(&step.task).into_owned(),
                    wait: step.wait,
                })
            });
            let with: BTreeMap<_, _> = automation
                .with
                .iter()
                .map(|(name, value)| (name.clone(), clean(value).into_owned()))
                .collect();
            arrival.automations.push(AutomationPlan {
                id: AutomationId::random(),
                name: clean(&automation.name).into_owned(),
                event: automation.event.clone(),
                with,
                only_if: automation.only_if.clone(),
                missing: automation.missing,
                gather: automation.gather,
                steps: steps.collect::<Result<_, _>>()?,
                ask: ARRIVES_ASKING,
                on: false,
            });
        }
        arrival.bots.push(Arriving {
            id: id.clone(),
            profile: profile(bot)?,
            skills: bot
                .skills
                .iter()
                .cloned()
                .map(draft)
                .collect::<Result<_, _>>()?,
            routines,
            like: None,
        });
    }
    Ok(arrival)
}

fn draft(skill: FileSkill) -> Result<SkillDraft, CoreError> {
    skills::checked(SkillDraft {
        id: SkillId::random(),
        name: clean(&skill.name).into_owned(),
        about: clean(&skill.about).into_owned(),
        text: clean(&skill.text).into_owned(),
        icon: skill.icon,
        color: skill.color,
        version: 0,
        agent_ids: Vec::new(),
        files: Some(skill.files.into_iter().filter_map(|file| file.id).collect()),
    })
}

fn refused(problem: FileProblem) -> BotsRead {
    BotsRead {
        problem: Some(problem),
        ..BotsRead::default()
    }
}

/// The files as the person reads them before accepting.
fn shown(opened: Opened) -> BotsRead {
    let mut warnings = Warnings::default();
    let file = opened.file;
    let skill = |skill: &FileSkill, warnings: &mut Warnings| ShownSkill {
        name: warnings.shown(&skill.name),
        about: warnings.shown(&skill.about),
        text: warnings.shown(&skill.text),
        files: skill
            .files
            .iter()
            .map(|file| warnings.shown(&file.name))
            .collect(),
    };
    let mut bots = Vec::new();
    for bot in &file.bots {
        bots.push(ShownBot {
            name: warnings.shown(&bot.name),
            role: warnings.shown(&bot.role),
            shape: bot.shape,
            color: bot.color,
            way: warnings.shown(&bot.instructions),
            skills: bot
                .skills
                .iter()
                .map(|one| skill(one, &mut warnings))
                .collect(),
            routines: bot
                .routines
                .iter()
                .map(|one| ShownTask {
                    name: warnings.shown(&one.name),
                    when: Some(one.when.clone()),
                    event: None,
                    tasks: vec![warnings.shown(&one.task)],
                })
                .collect(),
            automations: bot
                .automations
                .iter()
                .map(|one| ShownTask {
                    name: warnings.shown(&one.name),
                    when: None,
                    event: Some(one.event.clone()),
                    tasks: one
                        .steps
                        .iter()
                        .map(|step| warnings.shown(&step.task))
                        .collect(),
                })
                .collect(),
        });
    }
    let skills = file
        .skills
        .iter()
        .map(|one| skill(one, &mut warnings))
        .collect();
    BotsRead {
        problem: None,
        bots,
        skills,
        memories: warnings.shown(opened.memories.trim()),
        ignored: opened.ignored.into_iter().collect(),
        warnings,
    }
}

/// The words of the names that are long enough to be told from other words, in small letters.
fn words_of(names: &[String]) -> Vec<String> {
    let mut words: Vec<_> = names
        .iter()
        .flat_map(|name| name.split(|c: char| !c.is_alphanumeric()))
        .filter(|word| word.chars().count() >= SHORTEST_NAME)
        .map(str::to_lowercase)
        .collect();
    words.sort_unstable();
    words.dedup();
    words
}

const TOO_MUCH: &str = "too much for one file: choose fewer bots";
/// What the files of the skills of one file of bots may weigh together.
const MOST_BYTES_OF_FILES: usize = 30 * 1024 * 1024;
const SHORTEST_NAME: usize = 3;
const SHORTEST_FOLDER: usize = 4;
const LEFT_OUT: &str = "…";

/// The text with each e-mail address left out.
fn without_addresses(text: &str) -> String {
    let of_an_address = |c: char| c.is_alphanumeric() || "@.+-_".contains(c);
    let mut kept = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        let end = rest.find(|c| !of_an_address(c)).unwrap_or(rest.len());
        let (word, after) = rest.split_at(end);
        // The point that ends a sentence is not of the address.
        let address = word.trim_end_matches('.');
        let is_one = address
            .split_once('@')
            .is_some_and(|(name, host)| !name.is_empty() && host.contains('.'));
        if is_one {
            kept.push_str(LEFT_OUT);
            kept.push_str(&word[address.len()..]);
        } else {
            kept.push_str(word);
        }
        let mut others = after.chars();
        if let Some(other) = others.next() {
            kept.push(other);
        }
        rest = others.as_str();
    }
    kept
}

/// The text with each whole word of `words` left out, however it is written.
fn without_words(text: &str, words: &[String]) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut word = String::new();
    let put = |word: &mut String, kept: &mut String| {
        let named = words.binary_search(&word.to_lowercase()).is_ok();
        kept.push_str(if named { LEFT_OUT } else { word });
        word.clear();
    };
    for c in text.chars() {
        if c.is_alphanumeric() {
            word.push(c);
        } else {
            put(&mut word, &mut kept);
            kept.push(c);
        }
    }
    put(&mut word, &mut kept);
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_left_out_and_a_handle_is_not() {
        let kept = without_addresses("Escreva a ana.b+x@loja.com.br. Siga @loja e a@b.");

        assert_eq!(kept, "Escreva a …. Siga @loja e a@b.");
    }

    #[test]
    fn a_name_is_left_out_as_a_word_and_not_inside_another() {
        let words = words_of(&["Ana Souza".to_owned(), String::new()]);

        let kept = without_words("ANA come banana; avise a ana-souza.", &words);

        assert_eq!(kept, "… come banana; avise a …-….");
    }
}
