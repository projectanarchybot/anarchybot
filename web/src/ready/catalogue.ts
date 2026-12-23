/**
 * Every ready thing. The bots are kept by the server, which gives them what is said of them; the
 * examples of each app are those of the app, read from where the app reads them.
 */
import { examples as automationExamples, readyPlan } from '../automations/plan'
import { FLOW_EXAMPLES, fromSample, SHAPES } from '../flows/examples'
import { at, fromExample, ROUTINE_EXAMPLES } from '../routines/examples'
import { newPlan } from '../routines/plan'
import { briefWhen } from '../routines/words'
import type { AgentColor, AutomationPlan, PathStep, Question, ReadyBot, RoutinePlan, ShownTask, When, Workspace } from '../lib/protocol'
import { automationHref, flowHref, routineHref } from '../lib/route'
import { t } from '../lib/page-texts'
import { more } from '../ui/moreIcons'
import type { IconSource } from '../ui/icons'
import type { Reach, Said } from './may'
import { r } from './words'

export const SUBJECTS = ['home', 'money', 'study', 'work', 'health'] as const
export type Subject = (typeof SUBJECTS)[number]

type Card = Said & { id: string; subject: Subject; title: string; detail: string }

export type ReadyBotCard = Card & {
  bot: true
  ready: ReadyBot
  /** The name it comes with. */
  name: string
  /** The bot as a file, in the format of any other. */
  file: string
  /** The jobs by which the person is known to have it. */
  jobs: string[]
}

export type ReadyStep = { title?: string; task: string; bot: boolean }

export type ReadyTaskCard = Card & {
  bot: false
  kind: 'routine' | 'automation' | 'flow'
  icon: IconSource
  tone: AgentColor | 'red'
  /** What a routine or an automation does, as it is read before it is accepted. */
  shown?: ShownTask
  /** One for each of its steps; a routine and an automation have one, done by a bot. */
  steps: ReadyStep[]
  /** Saves it, turned off, with the bot the person chose for each step done by one. */
  put: (workspace: Workspace, id: string, chosen: string[]) => Question
  href: (id: string) => string
}

export type ReadyCardData = ReadyBotCard | ReadyTaskCard

/** The bots, in the order they are shown. */
const BOTS = [
  { key: 'home', subject: 'home' },
  { key: 'money', subject: 'money' },
  { key: 'study', subject: 'study' },
  { key: 'trip', subject: 'work' },
] as const

export function botCards(ready: ReadyBot[]): ReadyBotCard[] {
  return BOTS.flatMap(({ key, subject }): ReadyBotCard[] => {
    const bot = ready.find((one) => one.key === key)
    if (!bot?.shelf) return []
    const { shape, color, ...reach } = bot.shelf
    const words = key === 'home' || key === 'money' ? t.firstUse.bots[key] : t.laterBots.bots[key]
    const { title, detail } = r.cards[key]
    const file = { anarchyBots: 1, bots: [{ name: words.name, role: title, instructions: words.instructions, shape, color }] }
    return [
      {
        bot: true,
        id: `bot:${key}`,
        subject,
        title,
        detail,
        reach,
        money: subject === 'money',
        ready: { ...bot, shape, color },
        name: words.name,
        file: JSON.stringify(file),
        jobs: [title, words.job],
      },
    ]
  })
}

type Task = Omit<ReadyTaskCard, 'bot' | 'id'> & { key: string }

const task = ({ key, ...one }: Task): ReadyTaskCard => ({ ...one, bot: false, id: `${one.kind}:${key}` })

type RoutineSeed = { key: string; subject: Subject; name: string; detail: string; reach: Reach; icon: IconSource; tone: AgentColor | 'red'; when: When; words: string; plan?: (workspace: Workspace, id: string) => RoutinePlan }

function routine({ key, subject, name, detail, reach, icon, tone, when, words, plan }: RoutineSeed): ReadyTaskCard {
  return task({
    key,
    kind: 'routine',
    subject,
    title: name,
    detail,
    reach,
    icon,
    tone,
    shown: { name, when, tasks: [words] },
    steps: [{ task: words, bot: true }],
    href: routineHref,
    put: (workspace, id, [agentId = '']) => {
      const base = plan?.(workspace, id) ?? { ...newPlan(workspace, id), name, task: words, when }
      return { type: 'putRoutine', routine: { ...base, agentId, on: false } }
    },
  })
}

type FlowSeed = { key: string; subject: Subject; name: string; detail: string; reach: Reach; steps: (workspace: Workspace, id: string) => PathStep[]; shown: ReadyStep[] }

function flow({ key, subject, name, detail, reach, steps, shown }: FlowSeed): ReadyTaskCard {
  return task({
    key,
    kind: 'flow',
    subject,
    title: name,
    detail,
    reach,
    waits: shown.some((step) => !step.bot),
    icon: 'waypoints',
    tone: 'pink',
    steps: shown,
    href: flowHref,
    put: (workspace, id, chosen) => {
      let next = 0
      const done = steps(workspace, id).map((step, position) => ({ ...step, agentId: shown[position]?.bot ? chosen[next++] : undefined }))
      return { type: 'putFlow', id, name, steps: done }
    },
  })
}

/** A flow of ours, whose last step may be the person's. */
function ownFlow(key: 'college' | 'customers', subject: Subject, reach: Reach, yours?: number): ReadyTaskCard {
  const { title, detail, steps } = r[key]
  const shown = steps.map(([name = '', text = ''], position) => ({ title: name, task: text, bot: position !== yours }))
  return flow({ key, subject, name: title, detail, reach, shown, steps: () => shown.map(({ title, task }) => ({ title, task, wait: false })) })
}

type AutomationSeed = { key: string; subject: Subject; name: string; detail: string; reach: Reach; icon: IconSource; tone: AgentColor | 'red'; words: string; event: string; plan: (id: string, agentId: string) => AutomationPlan }

function automation({ key, subject, name, detail, reach, icon, tone, words, event, plan }: AutomationSeed): ReadyTaskCard {
  return task({
    key,
    kind: 'automation',
    subject,
    title: name,
    detail,
    reach,
    icon,
    tone,
    shown: { name, event, tasks: [words] },
    steps: [{ task: words, bot: true }],
    href: automationHref,
    put: (_, id, [agentId = '']) => ({ type: 'putAutomation', automation: { ...plan(id, agentId), ask: 'always', on: false } }),
  })
}

/** What the examples of the apps reach for, and where they are shown. */
const ROUTINE_SHELF: Record<(typeof ROUTINE_EXAMPLES)[number]['key'], [Subject, Reach]> = {
  morning: ['home', { web: true, calendar: true }],
  month: ['money', {}],
  menu: ['home', {}],
  mail: ['work', { mail: true }],
  bills: ['money', {}],
  night: ['work', {}],
  week: ['home', { calendar: true }],
  meetings: ['work', { calendar: true }],
  news: ['home', { web: true }],
  study: ['study', {}],
  words: ['study', {}],
}
const FLOW_SHELF: Record<(typeof FLOW_EXAMPLES)[number], [Subject, Reach]> = {
  trip: ['home', { web: true, calendar: true }],
  birthday: ['home', {}],
  month: ['money', {}],
}
const AUTOMATION_SHELF: [Subject, Reach][] = [
  ['home', {}],
  ['work', { calendar: true }],
  ['money', {}],
]

/** The routines, automations and flows: ours first, then the examples of each app. */
export function taskCards(): ReadyTaskCard[] {
  const morning = r.morningBrief
  const bill = r.billArrives
  const medicine = r.medicine
  return [
    routine({ key: 'brief', subject: 'home', name: morning.title, detail: morning.detail, reach: { calendar: true, mail: true }, icon: more.sunMoon, tone: 'orange', when: at('07:00'), words: morning.task }),
    automation({
      key: 'billArrives',
      subject: 'money',
      name: bill.title,
      detail: bill.detail,
      reach: { mail: true },
      icon: more.receipt,
      tone: 'green',
      words: bill.task,
      event: 'mail_arrived',
      plan: (id, agentId) => readyPlan(id, agentId, 'mail_arrived', { name: bill.title, task: bill.task }),
    }),
    ownFlow('college', 'study', { web: true }),
    ownFlow('customers', 'work', {}, 2),
    routine({ key: 'medicine', subject: 'health', name: medicine.title, detail: medicine.detail, reach: {}, icon: 'heartPulse', tone: 'red', when: at('08:00'), words: medicine.task }),
    ...ROUTINE_EXAMPLES.map(({ key, when }) => {
      const [subject, reach] = ROUTINE_SHELF[key]
      const { name, task: words } = t.routinesPage.examples[key]
      return routine({ key, subject, name, detail: briefWhen(when), reach, icon: 'alarmClock', tone: 'blue', when, words, plan: (workspace, id) => fromExample(workspace, key, id) })
    }),
    ...FLOW_EXAMPLES.map((key) => {
      const [subject, reach] = FLOW_SHELF[key]
      const { who } = SHAPES[key]
      const sample: { name: string; steps: string[][] } = t.flows.samples[key]
      const shown = sample.steps.map(([title = '', text = ''], position) => ({ title, task: text, bot: who[position] !== null }))
      return flow({ key, subject, name: sample.name, detail: shown.map((step) => step.title).join(', '), reach, shown, steps: (workspace, id) => fromSample(workspace, key, id).steps })
    }),
    ...automationExamples('', ['']).map(({ plan, does }, position) => {
      const [subject, reach] = AUTOMATION_SHELF[position]!
      return automation({
        key: `${position}`,
        subject,
        name: plan.name,
        detail: does.charAt(0).toUpperCase() + does.slice(1),
        reach,
        icon: 'zap',
        tone: 'orange',
        words: does,
        event: plan.event,
        plan: (id, agentId) => automationExamples(id, [agentId])[position]!.plan,
      })
    }),
  ]
}

