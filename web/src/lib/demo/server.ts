import { choosable } from '../agents'
import { newProfile, offerOf } from '../page-agents'
import { begin } from '../begin'
import { parentFolder } from '../folders'
import {
  type MailDraft,
  Refusal,
  type AnswerSource,
  type Fact,
  type SkillFile,
  type Activity,
  type Agent,
  type Answer,
  type AnsweredRequest,
  type Arrangement,
  type Attachment,
  type CallListener,
  type Chosen,
  type Connection,
  type Conversation,
  type ConversationSummary,
  type DiffLine,
  type Engine,
  type Folder,
  type Message,
  type Sign,
  type Trip,
  type Profile,
  type Item,
  type ItemQuestion,
  type Question,
  type ReplyTo,
  type SearchFilters,
  type ServerEvent,
  type Settings,
  type BrowserEvents,
  type BrowserLine,
  type SignInNext,
  type TerminalEvents,
  type TerminalLine,
  type Workspace,
  type NewMessage,
  type Persona,
  type ReadyBot,
  type Wait,
  type Home,
  type Keep,
  type Sound,
  type LinkQuality,
  type MeetingQuestion,
  type NotingQuestion,
  type ListFolder,
  type WhyNotice,
  type VoiceOwn,
  type Adjustment,
} from '../protocol'
import { DemoTeams, guestWorkspace, teamsConversations, teamsWorkspace } from './teams'
import { DemoTeamCare, teamCareConversations, teamCareOrder, teamCareWorkspace } from './team-care'
import {
  answeredBefore,
  dueToday,
  readyAtHome,
  conversations,
  elsewhere,
  folders,
  handoffs,
  history,
  hostile,
  rent,
  rentSources,
  LOCKED_FOLDER,
  olderThan,
  pix,
  profileOf,
  proposedFor,
  replies,
  limits,
  states,
  teamwork,
  wholeFile,
  workspace,
  at,
  carService,
  address,
} from './data'
import { askKeyed } from './keyed'
import { askingConversations, askingWorkspace, dayConversations, dayHome, dayWorkspace } from './day'
import { boardItems, boardWorkspace, crowdItems, DemoBoard } from './board'
import { drawnPerformance, partsItems, partsWorkspace } from './parts'
import { changedProfiles, DemoBrowser } from './browser'
import { DemoBin } from './bin'
import { type CopiesStart, DemoCare } from './care'
import { COMPUTER_NAME, DemoComputer, OWN_BROWSER } from './computer'
import { callConversation, DemoCall, type CallScene } from './call'
import { DemoDesk } from './desk'
import { DemoGeneral } from './general'
import { DemoInside, insideConversations, insideOrder, insideInstructions, insideRoutines, insideWorkspace, type Inside } from './inside'
import { subjectConversations, subjectWorkspace } from './subject'
import { DemoMeetings, meetingCall, meetingConversations, meetingWorkspace } from './meetings'
import { DemoNoting } from './noting'
import { DemoMemory } from './memory'
import { asHouse, asViewer, DemoPeople } from './people'
import { crewWorkspace, DemoCrew, fairCard, partyCard } from './crew'
import { asProving, provingConversations } from './proof'
import { ideasConversations, ideasRows, ideasWorkspace } from './ideas'
import { DemoMore, moreConversations, moreWorkspace } from './more'
import { bringing, DOWNLOAD, LEARNED } from './sharing'
import { carFacts } from './known'
import { DemoSkills } from './skills'
import { changeAutomations, demoAutomations, demoOwn, demoPast, demoRuns, drawnAutomations, takenBack } from './automations'
import { arranged, changedWay, muted, shelved } from './arranging'
import { DemoBackground } from './background'
import { DemoFaces } from './faces'
import { contactsConversations, contactsOrder, contactsWorkspace } from './contacts'
import { DemoPages, pagesConversations, pagesOrder, pagesWorkspace } from './pages'
import { learnedConversations, learnedRoutines, learnedWorkspace } from './learned'
import { arrangedFolders } from './folders'
import { calendarOf, changeRoutines, comingAfter, dayRoutines, demoCalls, demoRoutines } from './routines'
import { searchIn } from './search'
import { ACCOUNTS, DemoLife, lifeThings, lifeWorkspace } from './life'
import { DemoTold, toldConversations, toldWorkspace } from './told'
import { DemoKept, DemoKeptAside, nearbyConversations, nearbyProfiles, nearbyWorkspace, paidConversations, paidWorkspace, sitesConversations, sitesWorkspace } from './sites'
import { DemoFiles } from './files'
import { DemoThings, thingsWorkspace } from './things'
import { DemoOffers } from './offers'
import { DemoServiceOffer, offeringConversation } from './serviceOffer'
import { DemoTools } from './tools'
import { demoCards, talkConversations, talkWorkspace } from './talk'
import { DemoKeptServers } from './kept-servers'
import { DemoTrust } from './trust'
import { servingConversation } from './serving'
import { DemoPrepared, preparedConversations, preparedWorkspace } from './prepared'
import { offersSignIn } from '../../engines/signIn'
import { DemoEntries } from './entry'
import { DemoTies } from './ties'
import {
  accountEntered,
  awaySettings,
  brokenSettings,
  changeSettings,
  toolInstalled,
  demoSettings,
  emptySettings,
  keysOnlySettings,
  signedInSettings,
  toollessSettings,
  listedSettings,
  registeredSettings,
  movePlan,
  offeringOneTouch,
  replaced,
  signedTo,
  linkService,
  storeSettings,
  triedService,
  TYPED_CLIENT_ADDRESS,
  without,
} from './settings'
import { askedAi } from './ai'
import { DemoForms, drawnForm } from './forms'
import { awayWorkspace, drawnAway, drawnConversations, drawnFlows, drawnMonthly, drawnRoutines, drawnTogether, drawnTrouble, drawnWaits, drawnWorkspace, ruledRoutines, ruledWorkspace } from './drawings'
import { drawnWatches, watchConversations } from './watches'
import { bookingConversations, bookingWorkspace } from './booking'
import { changeBatches, changeFlows, demoFlows, demoSources, mended, startedRun, versionsOf, type Versions } from './flows'
import { limitsOf } from './limits'
import { usageOf, yearOf } from './usage'
import { DemoPlaces, type PlacesStart } from './places'
import { DemoAccountServers } from './account-servers'
import { DemoVoice, heard, type VoiceStart } from './voice'

/** A ready bot that only writes in the lists of the person. */
const NOTHING = { web: false, files: false, calendar: false, mail: false }

const READY_BOTS: ReadyBot[] = [
  { key: 'agenda', shape: 'arch', color: 'orange' },
  { key: 'money', shape: 'clover', color: 'blue', shelf: { shape: 'clover', color: 'blue', ...NOTHING, mail: true } },
  { key: 'mail', shape: 'leaf', color: 'green' },
  { key: 'home', shape: 'shield', color: 'pink', shelf: { shape: 'shield', color: 'pink', ...NOTHING } },
  { key: 'research', shape: 'burst', color: 'yellow' },
  { key: 'study', shape: 'clover', color: 'violet', shelf: { shape: 'arch', color: 'orange', ...NOTHING, files: true } },
  { key: 'language', shape: 'leaf', color: 'yellow' },
  { key: 'trip', shape: 'burst', color: 'blue', shelf: { shape: 'burst', color: 'yellow', ...NOTHING, web: true } },
  { key: 'menu', shape: 'arch', color: 'green' },
  { key: 'health', shape: 'shield', color: 'orange' },
]

type Started = Extract<Question, { type: 'startAssistant' }>

/** `together` has a flow with steps at once and its versions, `trouble` flows with a step that failed, one past its deadline and one done for each item of a list, `things` has the money, the lists and the health of their drawings. `live` keeps going by itself. The others stand still, to be looked at and measured. `first` is a new server, before any choice, `keys` the same where only API keys are taken, `nobody` one prepared and with no bot yet, `viewer` is someone who only reads, `day` a day of the simple screens, `asks` the same when a bot asks for three things, `board` the same with what the drawings of its apps show, `crowd` a board with hundreds of cards, `hours` and `paths` the same as the drawings of Rotinas and Fluxos show it, `rules` as the one of the rules of a routine, `away` as the one of who comes back after long, `watch` with what is watched and compared, `sites` as the one of the passwords, `talk` as what is done with a message, `nearby` as those of the browser that ask where the person is and list its profiles, `care` as looking after the bots, `booking` as a page filled in up to its last button, `meet` as the meeting of a group, `sources` as an answer that says where it came from, `remembered` as one that says what of the memory went with it, `quote` as a skill with files, examples and a change to try, `house` with the people of the drawings, who divide things and use a bot, `life` with a calendar and e-mail linked, as those of Agenda and E-mail, `teams` with the team of the drawing of the panel, `guest` as someone from outside sees its group, `offers` as `day` with something offered, an app that stopped and the numbers of a week, and `contacts` with bots kept by subject and conversations left to read, `parts` as the drawing of a task in parts, `offering` with a bot that offers to link a service, and `prepared` with a bot offered, a memory another changed and a group of the house, and `documents` as `things` with files that are read, approved, presented and drawn on. */
export type Scene = 'live' | 'still' | 'states' | 'limits' | 'offline' | 'hostile' | 'first' | 'keys' | 'nobody' | 'team' | 'viewer' | 'day' | 'asks' | 'board' | 'crowd' | 'hours' | 'paths' | 'life' | 'things' | 'rules' | 'away' | 'watch' | 'pages' | 'sources' | 'sites' | 'nearby' | 'house' | 'care' | 'talk' | 'booking' | 'inside' | 'contacts' | 'meet' | 'teams' | 'guest' | 'offers' | 'learned' | 'together' | 'trouble' | 'parts' | 'form' | 'tidy' | 'remembered' | 'quote' | 'proof' | 'store' | 'more' | 'offering' | 'registered' | 'listed' | 'paid' | 'signin' | 'broken' | 'ties' | 'days' | 'prepared' | 'documents' | 'told' | 'crew' | 'waiting' | 'subject' | 'ideas' | 'serving'

type Turn = { conversationId: string; agentId: string; text: string }

/** A tool takes a moment to read what it is told. */
const READ_AFTER_MS = 600
/** Long enough to press the button that opens the page of a service. */
const COME_BACK_MS = 2000
const COORDINATOR_MS = 800

/** What the server says of an answer the routine of the bills brought. */
const DEMO_WHY: WhyNotice = { line: 'Avisei porque você pediu na rotina “Contas da semana”.', subject: 'Contas da semana', off: false }

/** Plays the part of the server inside the page, to show and measure the screen without one. */
export class DemoServer implements Connection {
  #scene: Scene
  #teamCare = new DemoTeamCare()
  #meetings = new DemoMeetings()
  #noting = new DemoNoting()
  #emit: (event: ServerEvent) => void = () => {}
  #flows = demoFlows
  #versions: Versions = new Map()
  #workspace: Workspace = workspace
  #order: Arrangement = { bots: [], groups: [], apps: [] }
  #settings: Settings = demoSettings
  #signingIn: string | undefined
  #answered: AnsweredRequest[] = answeredBefore
  #browserProfiles = nearbyProfiles
  #people: DemoPeople
  #crew: DemoCrew
  #routines = demoRoutines
  #listFolders: Record<'routines' | 'automations', ListFolder[]> = { routines: [], automations: [] }
  #persona: Persona = { callsMe: 'Marina', manner: 'close', length: 'medium', remember: '', subjects: [] }
  #automations = demoAutomations
  #waits: Wait[] = []
  #toldWaiting = new DemoTold()
  /** The question about the routines, while it waits for an answer. */
  #away: Home['away']
  #desk = new DemoDesk()
  #faces = new DemoFaces()
  #background = new DemoBackground((background) => this.#emit({ type: 'background', background }))
  #tools: DemoTools
  #entries = new DemoEntries()
  #care: DemoCare
  #computer = new DemoComputer()
  #bin = new DemoBin()
  #ties: DemoTies
  #trust: DemoTrust
  #prepared: DemoPrepared
  #keptServers: DemoKeptServers
  #accountServers: DemoAccountServers
  #life: DemoLife
  /** There is e-mail not seen yet, as the dot on its way in shows. */
  #newMail: boolean
  #pages: DemoPages
  #teams: DemoTeams
  #offers: DemoOffers
  #serviceOffer: DemoServiceOffer
  #forms: DemoForms
  #things: DemoThings
  #files: DemoFiles
  #forPages: DemoKept
  #aside: DemoKeptAside
  #board: DemoBoard
  #browser: DemoBrowser
  #general: DemoGeneral
  #memory: DemoMemory
  #inside: DemoInside
  #more: DemoMore
  #skills: DemoSkills
  #conversations: Map<string, Conversation>
  /** What each conversation still has to answer. The first turn is the one running. */
  #turns = new Map<string, Turn[]>()
  #running = new Map<string, { agentId: string; since: number; end: () => void; read: (messageId: string) => void }>()
  #profiles = new Map<string, Profile>()
  /** Conversations of the projects not on screen. */
  #elsewhere = new Map(Object.entries(elsewhere))
  #ids = 0
  /** Ends the wait for the coordinator, with nobody proposed. */
  #stopAssembly: (() => void) | undefined

  /** Absent without `voice=` in the address: a server that cannot hear and speak. */
  #voice: DemoVoice | undefined
  #voiceOwn: VoiceOwn = { wait: 'normal', speed: 100, reads: false }
  /** Recordings kept for conversations that do not exist yet. */
  #kept = new Map<string, Attachment[]>()

  #places: DemoPlaces
  /** Another server of the account asks for the copy kept here. */
  #copyAsked: boolean
  /** The card of the first steps was closed. */
  #stepsClosed = false
  #call: DemoCall | undefined

  constructor(scene: Scene, voice?: VoiceStart, call?: CallScene, places?: PlacesStart, copies?: CopiesStart, newMail?: boolean) {
    this.#browser = new DemoBrowser(places === 'lending' ? 'Casa' : undefined)
    this.#scene = scene
    this.#newMail = newMail ?? false
    this.#offers = new DemoOffers(scene === 'offers')
    this.#ties = new DemoTies(scene === 'ties')
    this.#forms = new DemoForms(scene === 'form')
    this.#places = new DemoPlaces(places)
    this.#keptServers = new DemoKeptServers(places === 'linked')
    this.#accountServers = new DemoAccountServers(places === 'several')
    const devices = this.#places.sessions
    if (devices.length > 0) this.#settings = { ...demoSettings, sessions: [demoSettings.sessions[0]!, ...devices] }
    this.#care = new DemoCare(copies, scene === 'serving')
    this.#copyAsked = copies === 'asked'
    this.#people = new DemoPeople(scene === 'house', scene === 'crew')
    this.#crew = new DemoCrew(scene === 'crew')
    if (call) this.#call = new DemoCall(call, scene === 'meet' ? meetingCall : undefined)
    if (voice) this.#voice = new DemoVoice(voice, (voice) => this.#setWorkspace({ voice }))
    const shownFirst = scene === 'states' ? states : scene === 'limits' ? limits : undefined
    const list = shownFirst
      ? [shownFirst, ...conversations.slice(1)]
      : scene === 'more'
        ? moreConversations
        : scene === 'ideas'
        ? ideasConversations
        : scene === 'hostile'
        ? [{ ...hostile, id: pix.id }]
        : scene === 'offering'
        ? [offeringConversation, ...dayConversations]
        : scene === 'sources'
        ? [{ ...rent, id: pix.id }]
        : scene === 'remembered'
        ? [{ ...carService, id: pix.id }]
        : scene === 'serving'
        ? [{ ...servingConversation, id: pix.id }]
        : scene === 'learned'
          ? learnedConversations
        : scene === 'team'
          ? [teamwork]
          : scene === 'day' || scene === 'offers' || scene === 'board' || scene === 'hours' || scene === 'life' || scene === 'things' || scene === 'documents' || scene === 'rules' || scene === 'away' || scene === 'parts' || scene === 'store' || scene === 'registered' || scene === 'listed'
            ? dayConversations
            : scene === 'sites'
              ? sitesConversations
              : scene === 'paid'
                ? paidConversations
              : scene === 'nearby'
                ? nearbyConversations
              : scene === 'booking'
                ? bookingConversations
              : scene === 'watch'
                ? watchConversations
                : scene === 'pages'
                  ? pagesConversations
                  : scene === 'paths'
                    ? drawnConversations
                    : scene === 'asks'
                      ? askingConversations
                      : scene === 'talk'
                        ? talkConversations
                      : scene === 'inside'
                        ? insideConversations
                      : scene === 'subject'
                        ? subjectConversations
                      : scene === 'care'
                        ? teamCareConversations
                        : scene === 'contacts'
                          ? contactsConversations
                        : scene === 'meet'
                          ? meetingConversations
                        : scene === 'teams' || scene === 'guest'
                          ? teamsConversations
                          : scene === 'proof'
                            ? provingConversations
                            : scene === 'told'
                              ? toldConversations
                              : scene === 'prepared'
                              ? preparedConversations
                              : conversations
    this.#conversations = new Map(list.map((conversation) => [conversation.id, conversation]))
    this.#serviceOffer = new DemoServiceOffer(this.#conversations, (event) => this.#emit(event))
    const isNew = scene === 'first' || scene === 'keys' || scene === 'nobody'
    this.#board = new DemoBoard(isNew || scene === 'away' ? [] : scene === 'life' ? lifeThings() : scene === 'crowd' ? crowdItems : scene === 'parts' ? partsItems : scene === 'crew' ? [...boardItems, partyCard, fairCard] : boardItems, (name) => this.#workspace.agents.find((one) => one.name === name)?.id)
    this.#life = new DemoLife(scene === 'life')
    // The drawings of the passwords, and of a text ready to be sent, have a mailbox connected.
    if (scene === 'sites' || scene === 'more') this.#life.accounts = ACCOUNTS
    this.#pages = new DemoPages(scene === 'pages')
    this.#teams = new DemoTeams(scene === 'teams')
    this.#things = new DemoThings(scene === 'things')
    this.#files = new DemoFiles(scene === 'things' || scene === 'documents', scene === 'documents')
    this.#forPages = new DemoKept(isNew)
    this.#aside = new DemoKeptAside(isNew, scene === 'sites')
    this.#trust = new DemoTrust(scene === 'paid')
    this.#prepared = new DemoPrepared(scene === 'prepared')
    this.#tools = new DemoTools(scene === 'broken', (engine) => (this.#settings = toolInstalled(this.#settings, engine)))
    // The drawing names Rui, who is not in every demonstration.
    this.#general = new DemoGeneral(scene === 'day' ? 'rui' : 'nina')
    this.#memory = new DemoMemory(isNew, scene === 'day', scene === 'inside' ? 12 : undefined)
    this.#inside = new DemoInside(this.#conversations, scene === 'inside')
    this.#more = new DemoMore(this.#conversations)
    this.#skills = new DemoSkills(isNew, scene === 'tidy', scene === 'quote')
    if (scene === 'remembered') this.#memory.known.add(carFacts())
    if (scene === 'board') this.#automations = drawnAutomations
    if (scene === 'day' || scene === 'store' || scene === 'registered' || scene === 'listed' || scene === 'offers' || scene === 'asks' || scene === 'board' || scene === 'parts' || scene === 'offering') {
      this.#workspace =
        scene === 'day' || scene === 'store' || scene === 'registered' || scene === 'listed' || scene === 'offers' || scene === 'offering' ? dayWorkspace : scene === 'asks' ? askingWorkspace : scene === 'parts' ? partsWorkspace() : boardWorkspace
      this.#flows = []
      this.#routines = dayRoutines
      if (scene === 'store') this.#settings = storeSettings
      if (scene === 'registered') this.#settings = registeredSettings
      if (scene === 'listed') this.#settings = listedSettings
      return
    }
    if (scene === 'subject') {
      this.#workspace = subjectWorkspace(insideWorkspace)
      this.#flows = []
      this.#routines = []
      return
    }
    if (scene === 'crew') {
      this.#workspace = crewWorkspace
      this.#flows = []
      this.#routines = dayRoutines
      return
    }
    if (scene === 'inside') {
      this.#workspace = insideWorkspace
      this.#order = insideOrder
      this.#flows = []
      this.#routines = insideRoutines
      this.#profiles.set('nina', { ...profileOf(insideWorkspace.agents[0]!, true), instructions: insideInstructions })
      this.#skills.equip('nina', ['pagamento', 'publicar', 'tela', 'documentar'])
      return
    }
    if (scene === 'more') {
      this.#workspace = moreWorkspace
      this.#flows = []
      this.#routines = []
      return
    }
    if (scene === 'ideas') {
      this.#workspace = ideasWorkspace
      this.#flows = []
      this.#routines = []
      return
    }
    if (scene === 'talk') {
      this.#workspace = talkWorkspace
      this.#flows = []
      this.#routines = dayRoutines
      return
    }
    if (scene === 'meet') {
      this.#workspace = meetingWorkspace
      this.#flows = []
      this.#routines = []
      return
    }
    if (scene === 'care') {
      this.#workspace = teamCareWorkspace
      this.#order = teamCareOrder
      this.#flows = []
      this.#routines = dayRoutines
      return
    }
    if (scene === 'teams') {
      this.#workspace = teamsWorkspace
      // As the drawing of the panel: nothing was chosen on any of them.
      for (const { id } of teamsWorkspace.agents) this.#trust.respond({ type: 'setTrust', agentId: id, trust: { areas: {}, apps: {} } }, [])
      this.#flows = []
      this.#routines = []
      return
    }
    if (scene === 'guest') {
      this.#workspace = guestWorkspace
      this.#flows = []
      this.#routines = []
      return
    }
    if (scene === 'contacts') {
      this.#workspace = contactsWorkspace
      this.#order = contactsOrder
      this.#flows = []
      this.#routines = []
      return
    }
    if (scene === 'pages') {
      this.#workspace = pagesWorkspace
      this.#order = pagesOrder
      this.#flows = []
      this.#routines = []
      return
    }
    if (scene === 'nearby') {
      this.#workspace = nearbyWorkspace
      this.#flows = []
      this.#routines = []
      return
    }
    if (scene === 'sites' || scene === 'booking' || scene === 'paid') {
      this.#workspace = scene === 'sites' ? sitesWorkspace : scene === 'paid' ? paidWorkspace : bookingWorkspace
      this.#flows = []
      this.#routines = []
      return
    }
    if (scene === 'life') {
      this.#workspace = this.#newMail ? { ...lifeWorkspace, mailNew: ['owner'] } : lifeWorkspace
      this.#flows = []
      this.#routines = dayRoutines
      return
    }
    if (scene === 'things' || scene === 'documents') {
      this.#workspace = thingsWorkspace
      this.#flows = []
      this.#routines = dayRoutines
      return
    }
    if (scene === 'told') {
      this.#workspace = toldWorkspace
      this.#flows = []
      this.#routines = []
      return
    }
    if (scene === 'rules') {
      this.#workspace = ruledWorkspace
      this.#flows = []
      this.#routines = ruledRoutines()
      this.#waits = drawnWaits()
      return
    }
    if (scene === 'watch') {
      this.#workspace = dayWorkspace
      this.#flows = []
      this.#routines = [...dayRoutines, ...drawnWatches()]
      return
    }
    if (scene === 'learned') {
      this.#workspace = learnedWorkspace
      this.#flows = []
      this.#routines = learnedRoutines()
      return
    }
    if (scene === 'away') {
      this.#workspace = awayWorkspace
      this.#flows = []
      this.#routines = dayRoutines
      this.#away = drawnAway()
      return
    }
    if (scene === 'form') {
      const drawn = drawnForm()
      this.#conversations = new Map(drawn.conversations.map((conversation) => [conversation.id, conversation]))
      this.#workspace = drawn.workspace
      this.#flows = drawn.flows
      this.#routines = []
      return
    }
    if (scene === 'together' || scene === 'trouble') {
      const drawn = scene === 'together' ? drawnTogether() : drawnTrouble()
      this.#workspace = drawn.workspace
      this.#flows = drawn.flows
      this.#versions = drawn.versions
      this.#routines = []
      return
    }
    if (scene === 'hours' || scene === 'paths') {
      // The drawing of Rotinas has nothing waiting for the person.
      this.#workspace = scene === 'hours' ? { ...drawnWorkspace, requests: [], runs: [] } : drawnWorkspace
      this.#flows = drawnFlows
      this.#routines = scene === 'hours' ? drawnRoutines() : drawnMonthly
      return
    }
    if (!isNew) {
      if (scene === 'signin') this.#settings = awaySettings
      if (scene === 'broken') this.#settings = brokenSettings
      if (scene === 'ties') this.#settings = offeringOneTouch(this.#settings)
      this.#workspace = { ...workspace, proposals: this.#memory.waiting, skillProposals: this.#skills.waiting, ...(scene === 'viewer' && asViewer), ...(scene === 'house' && asHouse), ...(scene === 'proof' && asProving), ...(scene === 'prepared' && preparedWorkspace) }
      return
    }
    const { models, modes } = workspace
    const project = { id: 'anarchy', name: 'anarchy', path: '~/anarchy-bot' }
    const empty = { project, projects: [{ ...project, conversations: 0 }], models, agents: [], conversations: [], requests: [], live: [] }
    this.#workspace = scene === 'nobody' ? { ...empty, modes: [{ personId: 'owner', advanced: false, later: true }] } : { ...empty, modes, preparing: 0, serverName: COMPUTER_NAME, browser: true, ownBrowser: OWN_BROWSER }
    // What the computer of a new server already has, asked in the address.
    const has = address?.get('has')
    this.#settings = scene === 'keys' ? keysOnlySettings : has === 'account' ? signedInSettings : has === 'notool' || has === 'nodownload' ? toollessSettings : emptySettings
    // Nothing arrives, as on a computer whose line is down.
    this.#tools.offline = has === 'nodownload'
    this.#routines = []
    this.#automations = []
    this.#flows = []
    // As the drawing of the last step has it.
    this.#general.answer({ type: 'setSelfUpdate', on: false }, true)
    this.#conversations.clear()
    this.#elsewhere.clear()
  }

  onCall(listener?: CallListener): void {
    this.#call?.listen(listener)
  }

  /** What is said or shown to the demo is not heard or seen. */
  callSound(): void {}

  callPicture(): void {}

  start(onEvent: (event: ServerEvent) => void): void {
    this.#emit = onEvent
    // `entry` in the address: accounts are entered by our registration; `down` says that is out.
    const entry = address?.get('entry')
    if (entry != null) this.#settings = { ...this.#settings, entry: { providers: ['google', 'microsoft', 'github', 'slack'], down: entry === 'down' } }
    // Any scene of a server a person named.
    const called = address?.get('called')
    if (called) this.#workspace = { ...this.#workspace, serverName: called, serverNamed: true }
    // The program about to start again, or just back from being out, asked in the address.
    const restart = address?.get('restart')
    if (restart === 'soon') this.#workspace = { ...this.#workspace, restarting: { at: Date.now() + 2 * 60_000, update: true } }
    if (restart === 'back') this.#workspace = { ...this.#workspace, wasOut: { from: Date.now() - 27 * 60_000, at: Date.now(), why: 'power' } }
    if (this.#voice) {
      const { state, parts } = this.#voice.ask('voice')
      const calls = parts.some((part) => part.kind === 'live' && part.there) || undefined
      this.#workspace = { ...this.#workspace, voice: state === 'on' ? 'on' : 'off', calls }
    }
    // The group of a meeting is called by itself, with no other conversation beside it.
    if (this.#call && this.#scene !== 'meet') {
      // The other bot began a moment ago, as the drawing has it.
      const conversation = this.#call.conversation()
      const activities = conversation.activities.map((one) => ({ ...one, since: Date.now() - 6000 }))
      this.#conversations.set(conversation.id, { ...conversation, activities })
      const { id, title, agentIds } = callConversation
      this.#workspace = { ...this.#workspace, conversations: [{ id, title, agentIds, latest: title }, ...this.#workspace.conversations] }
    }
    const anywhere = this.#places.anywhere
    const asked = this.#copyAsked && anywhere && { copyAsked: { id: '1', label: 'Reserva', replaces: 'Loja' } }
    this.#workspace = { ...this.#workspace, anywhere: asked ? { ...anywhere, ...asked } : anywhere }
    onEvent({ type: 'arranged', order: this.#order })
    onEvent({ type: 'workspace', workspace: this.#faces.told(this.#workspace) })
    if (this.#call) onEvent({ type: 'phone', phone: this.#call.phone() })
    if (this.#scene === 'offline') onEvent({ type: 'link', link: { state: 'offline', retryAt: Date.now() + 3000 } })
    if (this.#scene === 'waiting') onEvent({ type: 'link', link: { state: 'signedOut', expired: false, waiting: true } })
  }

  open(id: string): void {
    const conversation = this.#conversations.get(id)
    if (!conversation) return
    this.#emit({ type: 'conversation', conversation })
    if (id === pix.id && this.#scene === 'live') this.#finishReview()
  }

  async ask<Q extends Question>(question: Q): Promise<ReplyTo<Q['type']>> {
    return this.#respond(question) as ReplyTo<Q['type']>
  }

  /** As the drawing tells the way to the server: quick, with one fall this morning. */
  linkQuality(): LinkQuality {
    return { delays: [38], drops: [at(10, 12)] }
  }

  /** What each question gets back. Refusals are thrown, in the words of the server. */
  #respond(question: Question): unknown {
    switch (question.type) {
      // A browser has no notices of a phone to tell of.
      case 'phoneNotices':
        return []
      case 'takePhoneNotices':
        return
      case 'places':
      case 'confirmPerson':
      case 'setAccountSure':
      case 'linkExtension':
        return this.#places.ask(question)
      case 'joinAccount':
      case 'cancelJoin':
      case 'joinedAccount':
      case 'leaveAccount':
      case 'answerArrival':
      case 'setLending': {
        const places = this.#places.ask(question)
        this.#setWorkspace({ anywhere: this.#places.anywhere })
        return places
      }
      case 'setServerName':
        this.#name(question.name)
        return this.#general.answer({ type: 'general' }, this.#scene !== 'viewer')
      // Nothing is removed here: the screen of it stays until it is given up.
      case 'removeServer':
        this.#setWorkspace({ removal: question.copy ? { download: true, programGoes: true } : { at: Date.now() + 5 * 60_000, programGoes: true } })
        return { removal: this.#workspace.removal }
      case 'giveUpRemoval':
        this.#setWorkspace({ removal: undefined })
        return {}
      case 'postponeRestart': {
        const coming = this.#workspace.restarting
        if (coming) this.#setWorkspace({ restarting: { ...coming, at: coming.at + 10 * 60_000 } })
        return this.#general.answer({ type: 'general' }, this.#scene !== 'viewer')
      }
      case 'setBotsPaused':
        this.#setWorkspace({ botsPaused: question.paused || undefined })
        return this.#general.answer({ type: 'general' }, this.#scene !== 'viewer')
      case 'computer':
      case 'upkeep':
      case 'setAutostart':
      case 'setAwake':
      case 'setBotsFolder':
      case 'setOpening':
        return this.#computer.ask(question)
      case 'shutDown':
        return
      case 'prepare':
        // One that is over stays over.
        if (this.#workspace.preparing !== undefined) this.#setWorkspace({ preparing: question.step })
        return
      case 'getBrowser':
        return this.#setWorkspace({ ownBrowser: { state: 'coming', done: 45, total: 100 } })
      case 'botLater': {
        const personId = this.#workspace.me?.id ?? 'owner'
        return this.#setWorkspace({ preparing: undefined, modes: [{ personId, advanced: false, later: true }] })
      }
      case 'answerCard':
        this.#answerCard(question.id, question.yes)
        return this.#care.answer(question)
      case 'setCareAlone':
        // Turned on whole, the program comes on with it, as the server does.
        if (question.on && !this.#care.alone) {
          this.#general.answer({ type: 'setSelfUpdate', on: true }, true)
          this.#general.answer({ type: 'setUpdates', atNight: true, test: false }, true)
          this.#care.answer({ type: 'setToolsInDay', on: true })
        }
        return this.#care.answer(question)
      case 'careAlone':
      case 'removeExtra':
      case 'space':
      case 'cleanSpace':
      case 'happened':
      case 'fix':
      case 'fixing':
      case 'moments':
      case 'goBack':
      case 'ahead':
      case 'downloadCopy':
      case 'openCopy':
      case 'goBackOpened':
      case 'toolsInDay':
      case 'setToolsInDay':
      case 'checkup':
      case 'repair':
      case 'setAwayAddress':
      case 'setFigures':
      case 'appKeys':
      case 'makeAppKey':
      case 'removeAppKey':
      case 'appAsks':
      case 'connectorUses':
      case 'limitConnector':
      case 'copies':
      case 'copyKey':
      case 'setCopies':
      case 'copyToServer':
      case 'showCopiesKey':
      case 'stopCopies':
      case 'stopTakingCopies':
      case 'lookForCopies':
      case 'restoreCopy':
      case 'restoreState':
      case 'stopRestore':
        return this.#care.answer(question)
      case 'answerCopyAsk': {
        const copies = this.#care.answer(question)
        this.#setWorkspace({ anywhere: this.#places.anywhere })
        return copies
      }
      case 'bin':
      case 'binBack':
      case 'binErase':
      case 'binEmpty':
        return this.#bin.answer(question)
      case 'siteDesk':
      case 'putSiteDesk':
      case 'siteVisitors':
      case 'siteVisit':
      case 'answerVisitor':
      case 'telegramGroups':
      case 'allowTelegramGroup':
      case 'tell':
      case 'putTell':
      case 'removeTell':
      case 'sendTellAgain':
      case 'localAi':
      case 'dismissLocalAi':
      case 'whyNotConnected':
      case 'notesFolder':
      case 'setNotesFolder':
        return this.#ties.answer(question)
      case 'voice':
      case 'voiceInstall':
      case 'voiceCancel':
      case 'voiceRemove':
        return this.#voice?.ask(question.type)
      case 'voiceOwn':
        return this.#voiceOwn
      case 'setVoiceOwn':
        this.#voiceOwn = question.own
        return
      case 'callStart':
        // The call of a group is its meeting, which begins with it.
        if (this.#scene === 'meet') this.#meet({ type: 'meetingStart', id: 'segunda' })
        return this.#call?.ask(question)
      case 'callAnswer':
      case 'callTake':
        // It is here now, neither ringing nor elsewhere.
        this.#emit({ type: 'phone', phone: {} })
        return this.#call?.ask(question)
      case 'callDecline':
        return this.#emit({ type: 'phone', phone: {} })
      case 'callBack':
      case 'callHangUp':
      case 'callPlayed':
      case 'callCardShown':
      case 'callRecord':
      case 'callHold':
      case 'callInvite':
      case 'callDismiss':
        return this.#call?.ask(question)
      // Asked only by the apps: in a car, and to bring another phone in.
      case 'answerSaid':
      case 'listening':
      case 'pair':
        throw new Refusal('invalid')
      case 'sources':
        return this.#scene === 'remembered' ? this.#remembered() : rentSources
      case 'older':
        return olderThan(question.before, question.until)
      case 'takeAside':
        return this.#takeAside(question)
      case 'bringBack':
        return this.#bringBack(question)
      case 'linkCard':
        return this.#settings.linkCards ? (demoCards[question.url] ?? null) : null
      // Nobody of the demo has habits yet.
      case 'usual':
        return []
      // Nothing is kept here of subjects, and none is offered apart.
      case 'topics':
        return { topics: [] }
      case 'splitRows':
        return ideasRows
      case 'answerServiceOffer':
        return this.#serviceOffer.answer(question)
      case 'keepHere':
      case 'separate':
      case 'lookAgain':
      case 'askOnce':
      case 'answerRow':
        return undefined
      case 'search':
        return this.#search(question.text, question.projectId, question.filters)
      case 'favourite':
      case 'queue':
      case 'schedule':
      case 'reschedule':
      case 'unschedule':
      case 'sendOn':
        for (const event of this.#more.ask(question)) this.#emit(event)
        return undefined
      case 'usage':
        return usageOf(question.month, new Date())
      case 'myYear':
        return yearOf(new Date())
      case 'accountLimits':
        return limitsOf(this.#settings)
      case 'signIn':
        return this.#signIn(question.id, question.client !== undefined)
      case 'linkService': {
        // With `back=here` in the address, the service only sends back to the computer of the server.
        if (address?.get('back') === 'here') return { state: 'atTheComputer' }
        const { settings, next } = linkService(this.#settings, question.service, question.house === true)
        this.#settings = settings
        if (next.state === 'visit') {
          this.#signingIn = next.id
          this.#comeBack()
        }
        return next
      }
      case 'askAtTheComputer':
      case 'endLink':
        return undefined
      case 'folders':
        return { path: question.path, folders: this.#folders(question.path) }
      case 'addProject':
        return this.#addProject(question.path)
      case 'project':
        return this.#showProject(question.projectId)
      case 'profile':
        return this.#profile(question.agentId)
      case 'setModel': {
        const { agentId, engine, model, effort } = question
        const before = this.#profile(agentId)
        this.#keepAgent(agentId, { ...before, engine, model, effort })
        // Only another model is said in the conversation, not how much it thinks.
        return before.engine === engine && before.model === model ? undefined : this.#told(this.#inside.ask(question))
      }
      // The demonstration keeps what it shows as it is drawn.
      case 'mend':
      case 'showVersion':
      case 'erase':
      case 'explain':
      // Nothing of it is kept: there is nobody to tell, nor a server to leave.
      case 'reportAnswer':
        return
      case 'eraseAccount':
      case 'stay':
      case 'ownData':
      case 'setAudioDays':
        return {}
      case 'takeOwnData':
        return ''
      case 'entries':
      case 'disownEntry':
        return []
      case 'answerReports':
      case 'closeAnswerReport':
        return []
      case 'reportsOnward':
        return false
      case 'leaving':
      case 'leaveOld':
      case 'keepOld':
        return { conversations: [] }
      case 'offered':
      case 'room':
      case 'summarizeNow':
      case 'pins':
      case 'pin':
      case 'askApart':
      case 'keepApart':
      case 'botRules':
      case 'setBotFolders':
      case 'noticeChoices':
      case 'setNoticeChoice':
      case 'tables':
      case 'table':
      case 'putTable':
      case 'removeTable':
      case 'putRows':
      case 'removeRows':
      case 'tableCsv':
      case 'vote':
      case 'putVote':
      case 'castVote':
      case 'pagePicture':
      case 'conversationSummary':
      case 'putConversationSummary':
      case 'subjectNotes':
      case 'putSubjectNotes':
        return this.#told(this.#inside.ask(question))
      case 'createAgent':
      case 'updateAgent':
        return this.#keepAgent(question.agentId, question.profile)
      case 'botFile':
        return { name: this.#profile(question.agentIds[0]!).name, ...DOWNLOAD }
      case 'duplicateBot':
        return this.#arrive(question.newId, this.#profile(question.agentId))
      case 'readBots':
        return bringing(question.files)
      case 'acceptBots': {
        const { bots } = bringing(question.files)
        question.chosen.forEach((at, order) => {
          const bot = bots[at]
          if (!bot) return
          const { name, role, way: instructions, shape, color } = bot
          const id = order === 0 ? question.agentId : this.#newId()
          this.#arrive(id, { ...newProfile(this.#workspace, name), role, instructions, shape, color, autonomy: 'read' })
        })
        return
      }
      case 'learnFrom':
        return LEARNED
      case 'persona':
        return this.#persona
      case 'setPersona':
        this.#persona = question.persona
        return
      case 'readyBots':
        return READY_BOTS
      case 'readyTeams':
      case 'makeTeam':
      case 'linkTeam': {
        const { answer, change, conversation } = this.#teams.ask(question, this.#workspace)
        if (conversation) this.#conversations.set(conversation.id, conversation)
        if (change) this.#setWorkspace(change)
        return answer
      }
      case 'addBot': {
        const { agentId, name, role, instructions, shape, color } = question
        return this.#keepAgent(agentId, { ...newProfile(this.#workspace, name), role, instructions, shape, color })
      }
      case 'startAssistant':
        return this.#startAssistant(question)
      case 'livePages':
      case 'livePage':
      case 'madeBy':
      case 'tickPage':
      case 'keepPage':
      case 'sharePage':
      case 'restorePage':
      case 'removePage':
      case 'linkPage':
      case 'unlinkPage': {
        const inside = question.type === 'madeBy' ? this.#inside.made(question.agentId) : undefined
        if (inside) return inside
        const panel = question.type === 'livePage' && this.#teams.panel(question.id)
        if (panel) return panel
        const { answer, changed } = this.#pages.ask(question)
        if (changed) this.#setWorkspace({ pagesRev: (this.#workspace.pagesRev ?? 0) + 1 })
        return answer
      }
      case 'pause':
      case 'pauseRun':
      case 'hide':
      case 'retiring':
      case 'retire':
      case 'unretire':
      case 'changeBots':
      case 'lineUp':
      case 'boardLine': {
        const { answer, change, order } = this.#teamCare.ask(question, this.#workspace, this.#order)
        if (order) this.#arrange(order)
        if (change) this.#setWorkspace(change)
        return answer
      }
      case 'meetingPlan':
      case 'meetingSave':
      case 'meetingStart':
      case 'meetingPass':
      case 'meetingEnd':
      case 'meetingKeep':
      case 'meetingConfirm':
        return this.#noting.has(question) ? this.#note(question) : this.#meet(question)
      case 'notingStart':
        return this.#noting.start(question)
      case 'notingFinish':
        this.#note(question)
        return true
      case 'way': {
        const { set } = question
        if (set) this.#arrange({ ...this.#order, way: changedWay(this.#order.way, set) })
        return null
      }
      case 'arrange':
        return this.#arrange(arranged(this.#order, this.#workspace, question))
      case 'mute':
        return this.#arrange(muted(this.#order, question, Date.now()))
      case 'shelve':
        return this.#arrange(shelved(this.#order, question))
      case 'hideModel': {
        const others = (this.#order.models ?? []).filter((one) => one !== question.model)
        return this.#arrange({ ...this.#order, models: question.hidden ? [...others, question.model] : others })
      }
      case 'closeFirstSteps':
        this.#stepsClosed = true
        return
      // Too little to tell of, but for who is in their first days.
      case 'month':
        return this.#scene === 'days' ? { bots: 4, answers: 212, tasks: 38, routines: 61, noted: 47 } : { bots: 0, answers: 0, tasks: 0, routines: 0, noted: 0 }
      case 'startMenu':
        return this.#order.apps.length ? undefined : this.#arrange({ ...this.#order, apps: question.keys })
      case 'setBackground': {
        const { way, scene, hour, daily, plain } = question
        return this.#background.set({ way, scene, hour, daily, plain })
      }
      case 'removeBackgroundPhoto':
        return this.#background.removePhoto()
      case 'setMe': {
        this.#faces.write(question)
        this.#persona = { ...this.#persona, callsMe: question.callsMe }
        const personId = this.#workspace.me?.id ?? 'owner'
        const kept = this.#workspace.modes?.find((one) => one.personId === personId)
        return this.#setWorkspace({
          modes: [{ ...kept, personId, advanced: kept?.advanced ?? false, callsMe: question.callsMe }],
          ...(this.#workspace.people && { people: this.#workspace.people.map((one) => (one.id === personId ? { ...one, name: question.name } : one)) }),
        })
      }
      case 'setMode': {
        const personId = this.#workspace.me?.id ?? 'owner'
        return this.#setWorkspace({ modes: [{ personId, advanced: question.advanced }] })
      }
      case 'removeAgent':
        return this.#setWorkspace({
          agents: this.#workspace.agents.map((agent) => (agent.id === question.agentId ? { ...agent, removed: true } : agent)),
          groups: (this.#workspace.groups ?? [])
            .map((group) => ({ ...group, agentIds: group.agentIds.filter((id) => id !== question.agentId) }))
            .filter((group) => group.agentIds.length > 0),
        })
      case 'putFolder': {
        const { id, projectId, name } = question
        const folders = replaced(this.#workspace.folders ?? [], { id, projectId, name })
        return this.#setWorkspace({ folders: folders.sort((a, b) => a.name.localeCompare(b.name)) })
      }
      case 'removeFolder':
        return this.#setWorkspace({
          folders: without(this.#workspace.folders ?? [], question.id),
          conversations: this.#workspace.conversations.map((one) =>
            one.folderId === question.id ? { ...one, folderId: undefined } : one,
          ),
        })
      case 'moveConversation':
        return this.#setSummary(question.conversationId, { folderId: question.folderId })
      case 'putGroup': {
        const { id, projectId, name, agentIds } = question
        return this.#setWorkspace({ groups: replaced(this.#workspace.groups ?? [], { id, projectId, name, agentIds }) })
      }
      case 'removeGroup':
        return this.#setWorkspace({ groups: without(this.#workspace.groups ?? [], question.id) })
      case 'answer':
        return this.#answer(question.approvalId, question.answer)
      case 'shareLocation':
        return this.#answer(question.approvalId, 'once')
      case 'browserProfiles':
      case 'putBrowserProfile':
      case 'removeBrowserProfile':
        return (this.#browserProfiles = changedProfiles(this.#browserProfiles, question))
      case 'signedInSites':
      case 'leaveSite':
      case 'visitedAddresses':
      case 'uncover':
        return this.#aside.ask(question)
      case 'writeSignIn':
        return this.#answer(question.approvalId, 'once')
      case 'writePayment':
        if (!this.#forPages.takes(question.code)) throw new Refusal('changed')
        return this.#answer(question.approvalId, 'once')
      case 'keptForPages':
      case 'putSitePassword':
      case 'removeSitePassword':
      case 'putCertificate':
      case 'removeCertificate':
      case 'importSitePasswords':
      case 'putCard':
      case 'removeCard':
      case 'setCardCeilings':
      case 'setHiddenWord':
      case 'putPersonalData':
        return this.#forPages.ask(question)
      case 'undoAdjustment':
        return this.#undoAdjustment(question.id)
      case 'answered':
        return this.#answered
      // No request of the demonstration takes a code.
      case 'answerCode':
        return {}
      case 'trust':
      case 'setTrust':
      case 'payAlone':
      case 'setPayAlone':
      case 'appTools':
      case 'rules':
      case 'addRule':
      case 'removeRule':
      case 'deeds':
      case 'undoDeed':
      case 'writeFrom':
      case 'standing':
      case 'takeBack':
      case 'requestWaits':
      case 'setRequestWaits':
        return this.#trust.respond(question, this.#workspace.agents)
      case 'askToPrepare':
      case 'botTrials':
      case 'putBotTrials':
      case 'runBotTrials':
      case 'studyBot':
      case 'skillUsers':
      case 'shareSkill':
      case 'botOffer':
      case 'answerBotOffer':
      case 'botCarer':
      case 'setBotCarer':
      case 'noteChanges':
      case 'answerNoteChange':
      case 'groupFacts':
      case 'putGroupFact':
      case 'removeGroupFact':
        return this.#prepared.respond(question)
      case 'accountServers':
      case 'moveTarget':
      case 'moveTo':
      case 'moveBack':
      case 'serverInvite':
        return this.#accountServers.respond(question)
      case 'keptServers':
      case 'keepServer':
      case 'forgetServer':
        return this.#keptServers.respond(question)
      case 'home':
        return {
          callsMe: this.#persona.callsMe,
          ...(this.#away ? { ready: [], coming: [], away: this.#away } : this.#scene === 'day' || this.#scene === 'offers' || this.#scene === 'board' ? dayHome : { ready: readyAtHome, coming: comingAfter(this.#routines) }),
          ...this.#offers.home(),
          ...(this.#scene === 'days' && !this.#stepsClosed && { firstSteps: { asked: pix.id, photo: false, routine: false, called: false } }),
        }
      case 'wholeFile':
        return wholeFile
      case 'terminals':
      case 'openTerminal':
      case 'resizeTerminal':
      case 'closeTerminal':
      case 'previewPorts':
      case 'openPreview':
        return this.#desk.respond(question, this.#settings.terminal.on)
      case 'exportPlan':
        return movePlan
      case 'export':
        return '#/configuracoes'
      case 'flows':
        return this.#flows
      case 'putFlow':
      case 'acceptFlow':
      case 'removeFlow':
      case 'pauseFlow':
      case 'restoreFlow':
        this.#flows = changeFlows(this.#flows, question, this.#versions)
        this.#setWorkspace({ flowsRev: (this.#workspace.flowsRev ?? 0) + 1 })
        return this.#flows
      case 'flowForm':
      case 'putFlowForm':
      case 'switchFlowForm':
      case 'newFlowFormLink':
        return this.#forms.answer(question)
      case 'flowVersions': {
        const flow = this.#flows.find((one) => one.id === question.id)
        return flow ? versionsOf(this.#versions, flow) : []
      }
      case 'flowSources':
        return demoSources
      case 'mendStep':
        return this.#setWorkspace({ runs: mended(this.#workspace.runs ?? [], question) })
      case 'runFlowItems':
      case 'stopFlowItems':
      case 'goFlowItems':
        return this.#setWorkspace({ batches: changeBatches(this.#workspace.batches ?? [], question) })
      case 'runFlow':
        return this.#runFlow(question.id, question.conversationId, question.message)
      case 'stopFlow':
        return this.#setWorkspace({
          runs: (this.#workspace.runs ?? []).map((run) => (run.id === question.runId ? { ...run, state: 'stopped', waiting: false } : run)),
        })
      case 'routines':
      case 'putRoutine':
      case 'removeRoutine':
      case 'runRoutine':
      case 'answerRecipe':
        this.#routines = changeRoutines(this.#routines, question)
        return { list: this.#routines, public: false, folders: this.#listFolders.routines }
      case 'routineCalendar':
        return calendarOf(this.#routines, this.#automations, question, Date.now())
      case 'routineCalls':
        return demoCalls(Date.now())
      case 'routineFolders':
        this.#listFolders.routines = arrangedFolders(this.#listFolders.routines, question.change)
        return { list: this.#routines, public: false, folders: this.#listFolders.routines }
      case 'automationFolders':
        this.#listFolders.automations = arrangedFolders(this.#listFolders.automations, question.change)
        return { list: this.#automations, public: false, folders: this.#listFolders.automations, ...demoOwn }
      // The demo has no bot: the conversation only says what was asked of it.
      case 'testAutomation': {
        const [step] = question.automation.steps
        if (step) this.create(question.conversationId, [step.agentId], { id: this.#newId(), at: Date.now(), text: step.task })
        return
      }
      case 'whoWaits':
      case 'readyMessages': {
        const { waiting, request } = this.#toldWaiting.answer(question)
        if (request) {
          const { conversationId, messageId, approval } = request
          this.#setWorkspace({ requests: [request] })
          this.#emit({ type: 'approval', conversationId, messageId, approval })
        }
        return waiting
      }
      case 'waits':
        return this.#waits
      case 'cancelWait':
        this.#waits = without(this.#waits, question.id)
        return this.#waits
      case 'automations':
      case 'putAutomation':
      case 'setAutomation':
      case 'removeAutomation':
        this.#automations = changeAutomations(this.#automations, question)
        if (question.type !== 'automations') this.#setWorkspace({ automationsRev: (this.#workspace.automationsRev ?? 0) + 1 })
        return { list: this.#automations, public: false, folders: this.#listFolders.automations, ...demoOwn }
      case 'automationPast':
        return demoPast()
      case 'automationRuns':
        return demoRuns(this.#automations, question.id)
      case 'undoRun': {
        const { list, left } = takenBack(this.#automations, question.id, question.run)
        this.#automations = list
        this.#setWorkspace({ automationsRev: (this.#workspace.automationsRev ?? 0) + 1 })
        return left
      }
      case 'files':
      case 'sheet':
      case 'fileText':
      case 'fileChanges':
      case 'fileAccess':
      case 'fileLink':
      case 'openedFile':
      case 'keepPlace':
      case 'fileSlides':
      case 'fileBoard':
      case 'changeBoard':
        return this.#files.answer(question)
      case 'putFileFolder':
      case 'removeFileFolder':
      case 'moveFile':
      case 'setCell':
      case 'undoCell':
      case 'saveText':
      case 'restoreText':
      case 'makeCommonFolder':
      case 'takeFromCommon':
      case 'markFile':
      case 'setFileAccess':
      case 'linkFile':
      case 'unlinkFile':
      case 'askApproval':
      case 'approveFile':
      case 'askAdjustment':
      case 'dropApproval': {
        const answer = this.#files.answer(question)
        this.#filesChanged()
        return answer
      }
      case 'setLargestFile':
        this.#setWorkspace({ largestFile: question.bytes })
        return this.#settings
      case 'facts':
      case 'factHistory':
      case 'memoryFindings':
      case 'setTidying':
      case 'documentFiles':
        return this.#memory.known.answer(question)
      case 'correctFact':
      case 'restoreFact':
      case 'pinFact':
      case 'confirmFact':
      case 'answerFinding': {
        const answer = this.#memory.known.answer(question)
        this.#memoryChanged()
        return answer
      }
      case 'importMemory': {
        const came = this.#memory.import(question.text)
        this.#memoryChanged()
        return came
      }
      case 'answerImports':
        this.#memory.answerImports(question.keep)
        return this.#memoryChanged()
      case 'privateConversations':
        return []
      // It would answer with the thing made of a file, and the demonstration keeps no files.
      case 'keepDocument':
        throw new Refusal('invalid')
      case 'memory':
      case 'memoryPage':
      case 'memoryVersions':
      case 'searchMemory':
      case 'memoryNotes':
        return this.#memory.answer(question)
      case 'putMemoryPage':
      case 'removeMemoryPage':
      case 'restoreMemoryVersion':
      case 'removeMemoryNote':
      case 'answerProposal': {
        if (question.type === 'removeMemoryNote') this.#memory.known.answer(question)
        const answer = this.#memory.answer(question)
        this.#memoryChanged()
        return answer
      }
      case 'skills':
      case 'skill':
      case 'skillVersions':
      case 'skillFolder':
      case 'skillFolderFiles':
      case 'skillExamples':
      case 'proofCost':
      case 'proveSkill':
      case 'skillFindings':
      case 'joinSkills':
        return this.#skills.answer(question)
      case 'putSkill':
      case 'removeSkill':
      case 'keepExample':
      case 'removeExample':
      case 'restoreSkillVersion':
      case 'refuseSkillProposal':
      case 'answerSkillFinding': {
        const answer = this.#skills.answer(question)
        this.#skillsChanged()
        return answer
      }
      case 'handoffs':
        return this.#scene === 'first' ? [] : handoffs
      case 'assemble':
        return this.#assemble(question.engine, question.model)
      case 'stopAssembly':
        return this.#stopAssembly?.()
      case 'newCallAddress':
        return { url: `http://127.0.0.1:4173/call/${question.id}`, secret: 'demo-secret' }
      case 'testProvider':
        return triedService(question.address)
      case 'linkAi':
      case 'enterAi':
      case 'aiModels':
      case 'aiBalance': {
        const answered = askedAi(this.#settings, question)
        this.#settings = answered.settings
        return answered.report
      }
      case 'testConnector':
      case 'readyServices':
        return askKeyed(question)
      case 'people':
      case 'invite':
      case 'inviteLink':
      case 'removeInvite':
      case 'answerJoin':
      case 'setRole':
      case 'putRole':
      case 'removeRole':
      case 'removePerson':
      case 'rename':
      case 'botPeople':
      case 'setBotPeople':
      case 'shares':
      case 'setShare':
        return this.#people.answer(question)
      case 'taskTeam':
      case 'peopleUse':
      case 'setPersonLimit':
        return this.#crew.answer(question)
      case 'joinTask':
      case 'leaveTask':
      case 'leadTask':
      case 'finishPart':
      case 'deliver':
      case 'judge':
        this.#crew.answer(question)
        return this.#itemsChanged()
      case 'performance':
        return drawnPerformance(question.conversationId === undefined ? undefined : this.#conversations.get(question.conversationId)?.agentIds)
      case 'items':
        if (question.parts) return this.#board.parts()
        if (question.stage) return this.#board.list(question)
        if (question.kind === 'task') return this.#board.tasks()
        if (question.kind === undefined && question.text === undefined) return dueToday
        return this.#memory.known.items(question.kind) ?? this.#things.list(question)
      case 'revealItemField':
        return this.#memory.known.answer(question)
      case 'money':
      case 'itemLists':
      case 'itemChanges':
        return this.#things.answer(question)
      case 'saveItem':
      case 'moveItem':
      case 'finishItem':
      case 'removeItem':
      case 'undoItem':
      case 'changeList': {
        const item = this.#changeThing(question)
        this.#itemsChanged()
        return item
      }
      case 'startItem':
        return this.#startItem(question.id)
      case 'calendars':
      case 'addCalendar':
      case 'removeCalendar':
      case 'refreshCalendars':
      case 'putEvent': {
        const calendars = this.#life.calendar(question)
        if (question.type !== 'calendars' && question.type !== 'refreshCalendars') this.#lifeChanged('calendar')
        return calendars
      }
      case 'freeBusyChoices':
      case 'freeBusy':
        return this.#life.invited(question)
      case 'inviteToEvent':
      case 'setFreeBusy': {
        const answer = this.#life.invited(question)
        this.#lifeChanged('calendar')
        return answer
      }
      case 'agenda':
        return { items: this.#board.dated(question.from, question.to), events: this.#life.eventsBetween(question.from, question.to) }
      case 'mailSeen':
        return this.#setWorkspace({ mailNew: undefined })
      case 'mailAccounts':
      case 'addMailAccount':
      case 'removeMailAccount':
      case 'refreshMail':
      case 'mailList':
      case 'mailFolders':
      case 'starMail':
      case 'mailRules':
      case 'tryMailRule':
      case 'saveMailRule':
      case 'removeMailRule':
      case 'mailReplies':
      case 'mailMessage':
      case 'mailDrafts':
      case 'putMailDraft':
      case 'removeMailDraft':
      case 'sendMailDraft':
      case 'sortMail':
      case 'undoMailSort':
      case 'unsubscribeMail':
      case 'mailAwaited':
      case 'stopAwaitingMail':
      case 'unsendMail':
      case 'saveMailIdentity':
      case 'attachMailFile':
      case 'removeMailDraftFile':
      case 'keepMailFile': {
        const answer = this.#life.mail(question)
        if (!/^(mail(Accounts|List|Folders|Rules|Replies|Message|Drafts|Awaited)|tryMailRule)$/.test(question.type)) this.#lifeChanged('mail')
        return answer
      }
      case 'newCalendarFeed':
      case 'endCalendarFeed':
      case 'itemHistory':
      // Said by the app of a phone alone.
      case 'alarmDone':
        throw new Refusal('invalid')
      case 'quiet':
      case 'offering':
      case 'answerOffer':
        return this.#offers.respond(question)
      case 'accountEnter':
      case 'accountEntry':
      case 'accountCode':
      case 'accountStop': {
        const entry = this.#entries.answer(question, this.#settings)
        if (entry?.step === 'done') {
          if (entry.engine === 'acp') this.#tools.signedIn(entry.id)
          else this.#settings = accountEntered(this.#settings, entry.id, 'login')
        }
        return entry
      }
      case 'tools':
      case 'installTool':
      case 'updateTool':
      case 'removeTool':
      case 'stopInstalling':
      case 'tryTool':
      case 'saveTool':
        return this.#tools.answer(question, offersSignIn(this.#settings))
      case 'setNewBot': {
        const { engine, model } = question
        return this.#setWorkspace({ models: { ...this.#workspace.models, newBot: { engine, model } } })
      }
      case 'general':
      case 'setPace':
      case 'setTimeZone':
      case 'lookProgram':
      case 'updateProgram':
      case 'setSelfUpdate':
      case 'setUpdates':
      case 'setUsageMap':
      case 'restart':
      case 'stopProgram':
      case 'setBotDefault':
      case 'undoBotDefault':
        return this.#general.answer(question, this.#scene !== 'viewer')
      case 'endVisit':
        return this.#setWorkspace({ visit: undefined })
      case 'keepRoutines':
        this.#away = undefined
        if (!question.keep) this.#routines = this.#routines.map((one) => ({ ...one, on: false, next: undefined }))
        return this.#setWorkspace({ routinesRev: (this.#workspace.routinesRev ?? 0) + 1 })
      case 'testNotices':
        return [{ way: 'push', here: true }, { way: 'telegram' }]
      case 'whyNotice':
        return DEMO_WHY
      case 'quietNotice':
        return
      // The example has one person: nobody is away, and there is no group to keep to some.
      case 'away':
        return { answered: [], asking: [], standing: [], helpers: [] }
      case 'readers':
      case 'sumUpMissed':
        return []
      case 'tellGroup':
      case 'setWriters':
      case 'setGroupPhoto':
      case 'stopInGroup':
      case 'goAway':
      case 'comeBack':
      case 'showApart':
      case 'dropApart':
      case 'answerStandIn':
      case 'answerFor':
        return
      default:
        this.#settings = changeSettings(this.#settings, question)
        if (question.type === 'setLimit' && this.#workspace.spend) {
          this.#setWorkspace({ spend: { usedUsd: this.#workspace.spend.usedUsd, limitUsd: question.limitUsd } })
        }
        return this.#settings
    }
  }

  #told({ answer, events, changed }: Inside): unknown {
    for (const event of events ?? []) this.#emit(event)
    if (changed) this.#setWorkspace({ tablesRev: (this.#workspace.tablesRev ?? 0) + 1 })
    return answer
  }

  #memoryChanged(): void {
    this.#setWorkspace({ memoryRev: (this.#workspace.memoryRev ?? 0) + 1, proposals: this.#memory.waiting })
  }

  /** Another revision, and who has something linked. */
  #lifeChanged(which: 'calendar' | 'mail'): void {
    const owner = (linked: boolean) => (linked ? ['owner'] : undefined)
    this.#setWorkspace(
      which === 'calendar'
        ? { calendarRev: (this.#workspace.calendarRev ?? 0) + 1, calendarOf: owner(this.#life.calendars.length > 0) }
        : { mailRev: (this.#workspace.mailRev ?? 0) + 1, mailOf: owner(this.#life.accounts.length > 0), mailLeaving: this.#life.leaving() },
    )
  }

  /** A task is the board's; every other kind is of the things. */
  #changeThing(question: Extract<ItemQuestion, { type: 'saveItem' | 'moveItem' | 'finishItem' | 'removeItem' | 'undoItem' | 'changeList' }>) {
    if (question.type === 'moveItem') return this.#board.change(question)
    if (question.type === 'changeList' || question.type === 'undoItem') return this.#things.answer(question)
    const ofThings =
      question.type === 'saveItem'
        ? question.item.kind === undefined
          ? this.#things.has(question.item.id ?? '')
          : question.item.kind !== 'task'
        : this.#things.has(question.id)
    return ofThings ? this.#things.answer(question) : this.#board.change(question)
  }

  #filesChanged(): void {
    this.#setWorkspace({ filesRev: (this.#workspace.filesRev ?? 0) + 1 })
  }

  #itemsChanged(): void {
    this.#setWorkspace({ itemsRev: (this.#workspace.itemsRev ?? 0) + 1 })
  }

  #startItem(id: string): void {
    const item = this.#board.find(id)
    // Whoever is free takes a task nobody was given: here, the first bot.
    const agentId = item?.agentId ?? choosable(this.#workspace.agents)[0]?.id
    if (!item || !agentId) throw new Refusal('invalid')
    const conversationId = this.#newId()
    this.create(conversationId, [agentId], { id: this.#newId(), at: Date.now(), text: item.title })
    this.#board.start(id, conversationId, agentId)
    this.#itemsChanged()
  }

  #runFlow(flowId: string, conversationId: string, message: NewMessage): void {
    const flow = this.#flows.find((one) => one.id === flowId)
    if (!flow) throw new Refusal('invalid')
    this.create(conversationId, [...new Set(flow.steps.flatMap((step) => step.agentId ?? []))], { ...message, at: Date.now() })
    this.#setWorkspace({ runs: [...(this.#workspace.runs ?? []), startedRun(flow, conversationId)] })
  }

  #signIn(id: string, typed: boolean): SignInNext {
    this.#signingIn = id
    const connector = this.#settings.connectors.find((one) => one.id === id)
    if (!typed && connector?.address === TYPED_CLIENT_ADDRESS) return { redirect: 'http://127.0.0.1:4317/oauth/return' }
    if (address?.get('back') === 'here') return { atTheComputer: true }
    this.#comeBack()
    return { path: 'about:blank', host: 'contas.example.com' }
  }

  /** With `back=now` in the address, the service sends the browser back by itself. */
  #comeBack(): void {
    if (address?.get('back') !== 'now') return
    setTimeout(() => {
      this.#settings = signedTo(this.#settings, this.#signingIn, true)
      this.#serviceOffer.linked()
      this.#setWorkspace({ connectorsRev: (this.#workspace.connectorsRev ?? 0) + 1 })
    }, COME_BACK_MS)
  }

  #answer(approvalId: string, answer: Answer): void {
    const request = this.#workspace.requests.find((one) => one.approval.id === approvalId)
    if (!request) return this.#answerChange(approvalId, answer)
    const { conversationId, messageId, agentId, approval } = request
    setTimeout(() => {
      const conversation = this.#conversations.get(conversationId)
      const refused = answer === 'refuse'
      const answered = { ...approval, answer }
      this.#emit({ type: 'approval', conversationId, messageId, approval: answered })
      // The server itself sends to who waited: no step of the bot comes of that yes.
      if (approval.target !== 'tell_waiting') {
        this.#emit({
          type: 'step',
          conversationId,
          messageId,
          step: { id: approval.id, kind: approval.kind, target: approval.target, status: refused ? 'refused' : 'done', tookMs: 1400 },
        })
      }
      this.#setActivity(conversationId, agentId)
      if (conversation?.changes) {
        const { approvalMessageId: _, ...changes } = conversation.changes
        this.#emit({ type: 'changes', conversationId, changes })
      }
      this.#answered = [{ ...request, approval: answered, answeredAt: Date.now() }, ...this.#answered]
      this.#setWorkspace({ requests: this.#workspace.requests.filter((one) => one !== request) })
      this.#setSummary(conversationId, { waiting: 0 })
      this.#queue({
        conversationId,
        agentId,
        text: refused ? 'Certo, não fiz. O que você quer mudar antes?' : 'Pronto. Deu certo e nada mais mudou no projeto.',
      })
    }, 700)
  }

  /** A change shown before being made, which is listed with no other request. */
  #answerChange(approvalId: string, answer: Answer): void {
    for (const conversation of this.#conversations.values()) {
      const { id: conversationId, messages } = conversation
      const message = messages.find((one) => one.approval?.id === approvalId)
      if (!message?.approval) continue
      this.#emit({ type: 'approval', conversationId, messageId: message.id, approval: { ...message.approval, answer } })
      const { change } = message.approval
      if (change && answer !== 'refuse') {
        const { also, ...one } = change
        // The row that stands for several says how many they were.
        const after = change.setting === 'many' ? String(also?.length ?? 0) : one.after
        const adjustment = { ...one, after, id: approvalId, undone: false }
        // Kept in the conversation too, for it to be undone.
        const kept = messages.map((each) => (each === message ? { ...each, adjustments: [adjustment] } : each))
        this.#conversations.set(conversationId, { ...conversation, messages: kept })
        this.#emit({ type: 'adjusted', conversationId, messageId: message.id, adjustment })
      }
    }
  }

  /** The card says what became of it, as the server says. */
  #answerCard(id: string, yes: boolean): void {
    this.#changeRow(id, { after: yes ? 'done' : 'no' })
  }

  #undoAdjustment(id: string): undefined {
    this.#changeRow(id, { undone: true })
  }

  /** Tells of a row under an answer as it is now. */
  #changeRow(id: string, change: Partial<Adjustment>): void {
    for (const { id: conversationId, messages } of this.#conversations.values()) {
      for (const message of messages) {
        const adjustment = message.adjustments?.find((one) => one.id === id)
        if (adjustment) this.#emit({ type: 'adjusted', conversationId, messageId: message.id, adjustment: { ...adjustment, ...change } })
      }
    }
  }

  #search(text: string, projectId?: string, filters?: SearchFilters) {
    const here = this.#workspace.project?.id ?? ''
    const projectOf = (id: string) => [...this.#elsewhere].find(([, list]) => list.some((one) => one.id === id))?.[0] ?? here
    const all = [...this.#conversations.values()].map((conversation) => ({
      ...conversation,
      // The long one is all there to be found, however much of it was sent.
      messages: conversation.id === 'agenda' ? history : conversation.messages,
      projectId: projectOf(conversation.id),
    }))
    return searchIn(projectId ? all.filter((one) => one.projectId === projectId) : all, text, filters)
  }

  #folders(path: string): Folder[] {
    const slash = path.lastIndexOf('/')
    const wanted = path.slice(slash + 1)
    const inside = folders[path.slice(0, Math.max(0, slash))] ?? []
    return inside
      .filter((folder) => folder.name.startsWith(wanted))
      .map((folder) => ({ ...folder, projectId: this.#projectAt(folder.path)?.id }))
  }

  #projectAt(path: string) {
    return this.#workspace.projects.find((project) => project.path === path)
  }

  #addProject(path: string): string {
    const known = this.#projectAt(path)
    if (known) return known.id
    if (path === LOCKED_FOLDER || !folders[parentFolder(path)]?.some((folder) => folder.path === path)) {
      throw new Refusal('folder', 'the folder cannot be read')
    }
    const id = this.#newId()
    const name = path.slice(path.lastIndexOf('/') + 1)
    this.#elsewhere.set(id, [])
    this.#setWorkspace({ projects: [...this.#workspace.projects, { id, name, path, conversations: 0 }] })
    return id
  }

  #showProject(id: string): void {
    const { project, projects, conversations } = this.#workspace
    const next = projects.find((one) => one.id === id)
    if (!next) throw new Refusal('missing')
    if (project) this.#elsewhere.set(project.id, conversations)
    this.#setWorkspace({ project: next, conversations: this.#elsewhere.get(id) ?? [] })
  }

  /** Takes a moment, as a model does. */
  #assemble(engine: Engine, model: string): Promise<Profile[]> {
    return new Promise((resolve) => {
      const timer = setTimeout(() => resolve(proposedFor(engine, model)), COORDINATOR_MS)
      this.#stopAssembly = () => {
        clearTimeout(timer)
        resolve([])
      }
    })
  }

  /** As the server cleans a name, and with nothing written goes back to that of its computer. */
  #name(written: string): void {
    const name = written.split(/\s+/).filter(Boolean).join(' ')
    if ([...name].length > 40) throw new Refusal('invalid')
    this.#setWorkspace(name ? { serverName: name, serverNamed: true } : { serverName: COMPUTER_NAME, serverNamed: undefined })
  }

  /** The first bot a person makes, which also ends the preparing of a new server. */
  #startAssistant({ agentId, conversationId, messageId, name, role, instructions, shape, color, greeting }: Started): void {
    this.#keepAgent(agentId, { ...newProfile(this.#workspace, name), role, instructions, shape, color })
    const message = { id: messageId, agentId, at: Date.now(), text: greeting }
    this.#conversations.set(conversationId, {
      id: conversationId,
      title: greeting,
      agentIds: [agentId],
      messages: [message],
      hasOlder: false,
      activities: [],
    })
    const personId = this.#workspace.me?.id ?? 'owner'
    const { projects } = this.#workspace
    this.#setWorkspace({
      preparing: undefined,
      projects: projects?.map((one) => ({ ...one, conversations: one.conversations + 1 })),
      modes: [{ personId, advanced: false, assistantId: agentId }],
      conversations: [{ id: conversationId, title: greeting, agentIds: [agentId], latest: greeting, waiting: 0 }],
    })
  }

  #profile(agentId: string): Profile {
    const agent = this.#workspace.agents.find((one) => one.id === agentId)
    if (!agent) throw new Refusal('missing')
    const main = this.#workspace.modes?.some((mode) => mode.assistantId === agentId)
    const profile = this.#profiles.get(agentId) ?? profileOf(agent, main)
    return { ...profile, tools: { ...profile.tools, skills: this.#skills.of(agentId) } }
  }

  /** A copy or a bot from a file: a name that is taken gets a number. */
  #arrive(id: string, profile: Profile): void {
    const taken = new Set(this.#workspace.agents.map((one) => one.name))
    let name = profile.name
    for (let number = 2; taken.has(name); number += 1) name = `${profile.name} ${number}`
    this.#keepAgent(id, { ...profile, name })
  }

  #skillsChanged(): void {
    this.#setWorkspace({ skillsRev: (this.#workspace.skillsRev ?? 0) + 1, skillProposals: this.#skills.waiting })
  }

  #keepAgent(id: string, profile: Profile): void {
    const { agents } = this.#workspace
    if (choosable(agents).some((other) => other.id !== id && other.name === profile.name)) {
      throw new Refusal('taken')
    }
    this.#profiles.set(id, profile)
    this.#skills.equip(id, profile.tools.skills)
    this.#skillsChanged()
    const { name, role, engine, model, shape, color, limitUsd, team } = profile
    const known = agents.find((agent) => agent.id === id)
    // The level it works at, as the server says it: the one chosen, or else the one of the model.
    const offer = offerOf(this.#workspace, engine, model)
    const effort = offer?.efforts?.includes(profile.effort ?? '') ? profile.effort : offer?.defaultEffort
    const next: Agent = { ...known, id, name, role, engine, model, effort, shape, color, limitUsd, team: team.delegates ? team : undefined }
    this.#setWorkspace({ agents: known ? agents.map((agent) => (agent.id === id ? next : agent)) : [...agents, next] })
  }

  create(id: string, agentIds: string[], message: Message, files: File[] = [], folderId?: string, keepsNothing = false): void {
    const conversation = { ...begin(id, agentIds, message), ...(keepsNothing && { title: '' }), attachments: this.#kept.get(id) }
    this.#conversations.set(id, conversation)
    if (files.length > 0) this.attach(id, files)
    // The server shows a new conversation whole, with what was already kept for it.
    if (this.#kept.has(id)) this.#setAttachments(id, (attachments) => attachments)
    // One that keeps nothing is in no list.
    if (!keepsNothing) {
      this.#setWorkspace({
        conversations: [{ id, title: conversation.title, agentIds, latest: message.text, waiting: 0, folderId }, ...this.#workspace.conversations],
        projects: this.#workspace.projects.map((one) =>
          one.id === this.#workspace.project?.id ? { ...one, conversations: one.conversations + 1 } : one,
        ),
      })
    }
    this.#reply(id, message)
  }

  send(id: string, message: Message): void {
    if (this.#life.rewrite(message.text)) this.#lifeChanged('mail')
    // Kept, for a conversation that is opened only afterwards.
    const conversation = this.#conversations.get(id)
    if (conversation) this.#conversations.set(id, { ...conversation, messages: [...conversation.messages, message] })
    this.#reply(id, message, (answered) => this.#emit({ type: 'message', conversationId: id, message: { ...message, answered } }))
  }

  steer(conversationId: string, message: Message, agentId: string): void {
    const running = this.#running.get(conversationId)
    const called = this.#called(message.text)
    if (running?.agentId !== agentId || (called.length > 0 && !called.includes(agentId))) return this.send(conversationId, message)
    this.#emit({ type: 'message', conversationId, message })
    setTimeout(() => running.read(message.id), READ_AFTER_MS)
  }

  stopAndSend(conversationId: string, message: Message, agentId: string): void {
    this.stop(conversationId, agentId)
    this.send(conversationId, message)
  }

  react(conversationId: string, messageId: string, sign?: Sign, say?: NewMessage): void {
    const message = this.#conversations.get(conversationId)?.messages.find((one) => one.id === messageId)
    if (!message || message.approval) return
    const mine = this.#workspace.me?.id
    const others = (message.reactions ?? []).filter((one) => one.by !== mine)
    message.reactions = sign ? [...others, { sign, ...(mine && { by: mine }) }] : others
    this.#emit({ type: 'reacted', conversationId, messageId, reactions: message.reactions })
    const last = this.#conversations.get(conversationId)?.messages.at(-1)
    if (say && last === message && /\?\W*$/.test(message.text)) {
      this.send(conversationId, { ...say, at: Date.now(), quotes: [{ messageId, piece: message.text }] })
    }
  }

  reassign(conversationId: string, messageId: string, agentId: string): void {
    this.#emit({ type: 'marked', conversationId, messageId })
    const before = this.#running.get(conversationId)?.agentId
    if (before !== undefined && before !== agentId) this.stop(conversationId, before)
    this.#queue({ conversationId, agentId, text: replies[agentId] ?? 'Certo.' })
  }

  browser(conversationId: string, events: BrowserEvents): BrowserLine {
    const conversation = this.#workspace.conversations.find((one) => one.id === conversationId)
    return this.#browser.line(events, conversation?.agentIds.includes('nina') === false ? conversation.agentIds[0]! : 'nina')
  }

  async terminal(_: string, events: TerminalEvents): Promise<TerminalLine> {
    return this.#desk.terminal(events)
  }

  stop(conversationId: string, agentId: string): void {
    this.#running.get(conversationId)?.end()
    this.#setActivity(conversationId, agentId, { agentId, state: 'stopped' })
    this.#next(conversationId)
  }

  resume(conversationId: string, agentId: string): void {
    this.#queue({ conversationId, agentId, text: 'Continuando de onde parei. Falta só rodar os testes de novo.' })
  }

  waitReset(conversationId: string, agentId: string): void {
    this.#setActivity(conversationId, agentId, { agentId, state: 'paused', until: Date.now() + 3_600_000 })
  }

  rename(conversationId: string, title: string): void {
    const conversation = this.#conversations.get(conversationId)
    if (!conversation) return
    this.#conversations.set(conversationId, { ...conversation, title })
    this.#emit({ type: 'title', conversationId, title })
    this.#setSummary(conversationId, { title })
  }

  remove(conversationId: string): void {
    this.#turns.delete(conversationId)
    this.#running.get(conversationId)?.end()
    this.#conversations.delete(conversationId)
    this.#emit({ type: 'removed', conversationId })
    const { conversations, projects, project, requests } = this.#workspace
    const listed = conversations.some((one) => one.id === conversationId)
    this.#setWorkspace({
      conversations: conversations.filter((one) => one.id !== conversationId),
      requests: requests.filter((one) => one.conversationId !== conversationId),
      projects: projects.map((one) => (listed && one.id === project?.id ? { ...one, conversations: one.conversations - 1 } : one)),
    })
  }

  removeAttachment(conversationId: string, id: string): void {
    this.#setAttachments(conversationId, (attachments) => attachments.filter((one) => one.id !== id))
  }

  attach(conversationId: string, files: File[]): void {
    const added = files.map((file) => ({
      id: this.#newId(),
      name: file.name,
      bytes: file.size,
      kind: file.type.startsWith('image/') ? ('image' as const) : ('text' as const),
    }))
    this.#setAttachments(conversationId, (attachments) => [...attachments, ...added])
  }

  #setAttachments(conversationId: string, change: (attachments: Attachment[]) => Attachment[]): void {
    const conversation = this.#conversations.get(conversationId)
    if (!conversation) return
    const attachments = change(conversation.attachments ?? [])
    this.#conversations.set(conversationId, { ...conversation, attachments })
    this.#emit({ type: 'attachments', conversationId, attachments })
  }

  /** The sentences of the drawing that are still kept, as what went with the answer. */
  #remembered(): AnswerSource[] {
    const known = this.#memory.known.answer({ type: 'facts' }) as Fact[]
    const went = new Set(carFacts().map((fact) => fact.id))
    return known.filter((fact) => went.has(fact.id)).map((fact) => ({ kind: 'note', id: fact.id, title: fact.text, fact }))
  }

  async attachToMail(draft: string, file: File): Promise<MailDraft> {
    const next = this.#life.attach(draft, file.name, file.size)
    this.#lifeChanged('mail')
    return next
  }

  async keepSkillFile(file: File): Promise<SkillFile> {
    return this.#skills.keepFile(file)
  }

  async keepFile(file: File): Promise<Item> {
    const item = this.#memory.known.keep(file)
    this.#files.add(item.id, file)
    this.#itemsChanged()
    return item
  }

  async hear(recording: File, keep?: Keep): Promise<string> {
    const said = heard()
    if (!keep) return said
    const kept: Attachment = {
      id: this.#newId(),
      name: recording.name,
      bytes: recording.size,
      kind: 'other',
      heard: said,
      saidIn: keep.messageId,
    }
    if (this.#conversations.has(keep.conversationId)) this.#setAttachments(keep.conversationId, (all) => [...all, kept])
    else this.#kept.set(keep.conversationId, [kept])
    return said
  }

  async sound(_: Sound): Promise<ReadableStream<Uint8Array>> {
    return this.#voice!.sound()
  }

  async wholeFile(): Promise<DiffLine[]> {
    return wholeFile
  }

  #finishReview(): void {
    this.#write(
      { conversationId: pix.id, agentId: 'ivo', text: 'o valor novo gera outra chave.\n\nGera, sim: a chave junta o pedido e o valor. Pode enviar.' },
      'pix-3',
      46_000,
    )
  }

  #called(text: string): string[] {
    return choosable(this.#workspace.agents)
      .filter((agent) => text.includes(`@${agent.name}`))
      .map((agent) => agent.id)
  }

  /** As the server: who is called, or else who the words are for, or else who already answers. */
  #reply(conversationId: string, message: Message, show: (answered?: Chosen) => void = () => {}): void {
    const conversation = this.#conversations.get(conversationId)
    if (!conversation) return show()
    const called = this.#called(message.text)
    const agentIds = [...new Set([...conversation.agentIds, ...called])]
    const chosen = called.length > 0 ? undefined : this.#choose(agentIds, message.text)
    show(chosen)
    if (agentIds.length > conversation.agentIds.length) {
      this.#conversations.set(conversationId, { ...conversation, agentIds })
      this.#emit({ type: 'team', conversationId, agentIds })
      this.#setSummary(conversationId, { agentIds })
    }
    const answering = chosen ? [chosen.agentId] : called
    for (const agentId of answering) this.#queue({ conversationId, agentId, text: replies[agentId] ?? 'Certo.' })
  }

  /** A rough stand-in for the server's choice: the first five letters of a word of a role. */
  #choose(agentIds: string[], text: string): Chosen | undefined {
    const [first] = agentIds
    if (first === undefined) return undefined
    if (agentIds.length === 1) return { agentId: first, why: 'only' }
    const said = text.toLocaleLowerCase()
    const fits = this.#workspace.agents.find(
      (agent) =>
        agentIds.includes(agent.id) &&
        agent.role
          .toLocaleLowerCase()
          .split(' ')
          .some((word) => word.length > 4 && said.includes(word.slice(0, 5))),
    )
    return fits ? { agentId: fits.id, why: 'role' } : { agentId: first, why: 'last' }
  }

  #queue(turn: Turn): void {
    const turns = this.#turns.get(turn.conversationId) ?? []
    this.#turns.set(turn.conversationId, [...turns, turn])
    if (this.#running.has(turn.conversationId)) this.#showQueue(turn.conversationId)
    else this.#next(turn.conversationId)
  }

  #next(conversationId: string): void {
    const [turn, ...rest] = this.#turns.get(conversationId) ?? []
    this.#turns.set(conversationId, rest)
    if (!turn) return
    const id = this.#newId()
    this.#emit({
      type: 'message',
      conversationId,
      message: { id, agentId: turn.agentId, at: Date.now(), text: '', open: true },
    })
    this.#setActivity(conversationId, turn.agentId, { agentId: turn.agentId, state: 'working', since: Date.now() })
    this.#write(turn, id, 0)
    this.#showQueue(conversationId)
  }

  #showQueue(conversationId: string): void {
    let before = this.#running.get(conversationId)?.agentId
    const seen = new Set([before])
    this.#turns.get(conversationId)?.forEach(({ agentId }, index) => {
      if (before && !seen.has(agentId)) {
        this.#setActivity(conversationId, agentId, { agentId, state: 'queued', position: index + 2, afterAgentId: before })
      }
      seen.add(agentId)
      before = agentId
    })
  }

  /** Lets the text out in small pieces, at about the pace of a fast model. */
  #write(turn: Turn, messageId: string, alreadyMs: number): void {
    const { conversationId, agentId, text } = turn
    const started = Date.now() - alreadyMs
    let at = 0
    let id = messageId
    const open = () =>
      this.#emit({ type: 'message', conversationId, message: { id, agentId, at: Date.now(), text: '', open: true } })
    const close = () => this.#emit({ type: 'closed', conversationId, messageId: id })
    const read = (told: string) => {
      this.#emit({ type: 'marked', conversationId, messageId: told, readBy: agentId })
      close()
      id = this.#newId()
      open()
    }
    const timer = setInterval(() => {
      if (at >= text.length) {
        end()
        this.#setActivity(conversationId, agentId, { agentId, state: 'done', tookMs: Date.now() - started })
        this.#next(conversationId)
        return
      }
      this.#emit({ type: 'text', conversationId, messageId: id, text: text.slice(at, at + 4) })
      at += 4
    }, 24)
    const end = () => {
      clearInterval(timer)
      this.#running.delete(conversationId)
      this.#showLive()
      close()
    }
    this.#running.set(conversationId, { agentId, since: started, end, read })
    this.#showLive()
  }

  #showLive(): void {
    const live = [...this.#running].map(([conversationId, { agentId, since }]) => ({
      conversationId,
      activity: { agentId, state: 'working' as const, since },
    }))
    this.#setWorkspace({ live })
  }

  /** Like the server, tells the whole list. `done` is told once and not kept. */
  #setActivity(conversationId: string, agentId: string, next?: Activity): void {
    const conversation = this.#conversations.get(conversationId)
    if (!conversation) return
    const others = conversation.activities.filter((one) => one.agentId !== agentId && one.state !== 'done')
    const activities = next ? [...others, next] : others
    this.#conversations.set(conversationId, { ...conversation, activities })
    this.#emit({ type: 'activities', conversationId, activities })
  }

  #takeAside({ conversationId, messageId, newConversationId }: Extract<Question, { type: 'takeAside' }>): void {
    const parent = this.#conversations.get(conversationId)
    const message = parent?.messages.find((one) => one.id === messageId)
    if (!parent || !message) throw new Refusal('missing')
    const title = message.text.split('\n')[0]!.slice(0, 60)
    const trip = { kind: 'left' as const, conversationId: newConversationId, title, at: Date.now(), after: messageId }
    this.#conversations.set(newConversationId, {
      ...parent,
      id: newConversationId,
      title,
      messages: [{ ...message, id: this.#newId() }],
      activities: [],
      trips: [],
      from: { id: conversationId, title: parent.title },
    })
    this.#putTrips(parent, [...(parent.trips ?? []), trip])
  }

  #bringBack({ conversationId, messageId }: Extract<Question, { type: 'bringBack' }>): void {
    const child = this.#conversations.get(conversationId)
    const parent = child?.from && this.#conversations.get(child.from.id)
    const message = child?.messages.find((one) => one.id === messageId)
    if (!child || !parent || !message) throw new Refusal('missing')
    const summary = message.text.split('\n')[0]!
    const trip = { kind: 'back' as const, conversationId, title: child.title, at: Date.now(), after: parent.messages.at(-1)?.id, summary }
    this.#putTrips(parent, [...(parent.trips ?? []), trip])
  }

  #putTrips(conversation: Conversation, trips: Trip[]): void {
    this.#conversations.set(conversation.id, { ...conversation, trips })
    this.#emit({ type: 'trips', conversationId: conversation.id, trips })
  }

  async notePiece(): Promise<number> {
    return 204
  }

  #note(question: MeetingQuestion | NotingQuestion): undefined {
    const record = this.#noting.ask(question)
    this.#emit({ type: 'meetings', conversationId: record.conversationId, meetings: [record] })
  }

  #meet(question: MeetingQuestion): undefined {
    const [group] = meetingConversations
    const { meetings, said = [] } = this.#meetings.ask(question)
    const conversation = this.#conversations.get(group!.id)!
    this.#conversations.set(conversation.id, { ...conversation, meetings, messages: [...conversation.messages, ...said] })
    this.#emit({ type: 'meetings', conversationId: conversation.id, meetings })
    for (const message of said) this.#emit({ type: 'message', conversationId: conversation.id, message })
    if (question.type === 'meetingEnd') this.#call?.ask({ type: 'callHangUp', callId: 'demo-call' })
  }

  async keepPhoto(photo: Blob, color: string): Promise<void> {
    this.#background.keepPhoto(photo, color)
  }

  faceAddress(): string {
    return this.#faces.address
  }

  photoAddress(): string {
    return this.#background.address
  }

  #arrange(order: Arrangement): void {
    this.#order = order
    this.#emit({ type: 'arranged', order })
  }

  #setSummary(conversationId: string, change: Partial<ConversationSummary>): void {
    this.#setWorkspace({
      conversations: this.#workspace.conversations.map((one) => (one.id === conversationId ? { ...one, ...change } : one)),
    })
  }

  #setWorkspace(change: Partial<Workspace>): void {
    this.#workspace = { ...this.#workspace, ...change }
    this.#emit({ type: 'workspace', workspace: this.#faces.told(this.#workspace) })
  }

  #newId(): string {
    return `demo-${++this.#ids}`
  }
}

const SCENES: readonly Scene[] = ['documents', 'board', 'life', 'crowd', 'live', 'still', 'states', 'limits', 'offline', 'hostile', 'first', 'keys', 'nobody', 'team', 'viewer', 'day', 'asks', 'hours', 'paths', 'things', 'rules', 'away', 'watch', 'pages', 'sources', 'sites', 'nearby', 'house', 'care', 'talk', 'booking', 'inside', 'contacts', 'meet', 'teams', 'guest', 'offers', 'learned', 'together', 'trouble', 'parts', 'form', 'tidy', 'remembered', 'quote', 'proof', 'store', 'more', 'offering', 'registered', 'listed', 'paid', 'signin', 'broken', 'ties', 'days', 'serving', 'ideas', 'subject', 'crew', 'waiting', 'told', 'prepared']

export function readScene(wanted: string): Scene {
  return SCENES.find((scene) => scene === wanted) ?? 'live'
}
