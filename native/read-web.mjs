// Reads the sources of the web into a shape that says nothing of any system.

import { readdirSync, readFileSync } from 'node:fs'
import { createRequire, registerHooks, stripTypeScriptTypes } from 'node:module'
import { constant } from '../.github/scripts/contract.mjs'

const WEB = new URL('../web/', import.meta.url)
// The parser Svelte reads with: the TypeScript of the web has none to give from JavaScript.
const { parse } = createRequire(new URL('package.json', WEB))('acorn')
const parsed = (source) => parse(source, { ecmaVersion: 'latest', sourceType: 'module', preserveParens: true })

// The files of the web import each other without the ending of the name.
registerHooks({
  resolve(specifier, context, next) {
    try {
      return next(specifier, context)
    } catch (error) {
      if (specifier.startsWith('.')) return next(`${specifier}.ts`, context)
      throw error
    }
  },
})

const read = (path) => readFileSync(new URL(path, WEB), 'utf8')
const load = (path) => import(new URL(path, WEB))

/** What the apps say. A path takes everything under it. */
const SAID = [
  'language', 'yesterday', 'today', 'back', 'remove', 'you', 'owner', 'ask', 'attach', 'send', 'settings', 'sections',
  'waitingForYou', 'openSearch', 'conversations', 'yourBots', 'createBot', 'groupsTitle', 'olderSubjects', 'mayISend',
  'apps', 'botState', 'agentState', 'askedBy', 'insteadOf', 'fromRoutine', 'fromApp', 'stepsDone', 'stepStatus', 'step',
  'requestNames', 'pill', 'refusal', 'unsent.said', 'atTime', 'onDay', 'loadingOlder', 'onlyReading',
  'conversationMenu', 'enter', 'homePage', 'requests', 'themes', 'settingsPage.groups', 'people.roles', 'form.name',
  'form.does', 'form.newAgent', 'attachments', 'authorize', 'authorizeAlways', 'authorizeTurn', 'sendingAnswer',
  'refuse', 'answers', 'goOn', 'stopHere', 'wants', 'appsPage.work', 'appsPage.life', 'appsPage.note', 'appsPage.search', 'appsPage.tip',
  'appNotes', 'form.shape', 'form.color', 'form.shapes', 'form.colors', 'unreachable', 'sayNow', 'sayAfter',
  'newConversation', 'askMe', 'readBy', 'cancel', 'close', 'copy', 'copied', 'toEnd', 'emptyTitle', 'notStarted', 'tomorrow', 'app',
  'voice', 'share', 'board', 'strip', 'arrange', 'folders', 'search', 'contacts', 'addForStep', 'chooseWay', 'start',
  'talk', 'unread', 'choose', 'noBot', 'teamCare.hide', 'teamCare.show', 'teamCare.hiddenCount', 'teamCare.line',
  'teamCare.unline', 'teamCare.next', 'teamCare.inLine', 'agendaPage.previous', 'agendaPage.next', 'agendaPage.add',
  'agendaPage.days', 'agendaPage.today', 'agendaPage.tomorrow', 'agendaPage.until', 'agendaPage.between',
  'agendaPage.at', 'agendaPage.allDay', 'agendaPage.nothing', 'agendaPage.change', 'agendaPage.takeOut',
  'agendaPage.calendarNamed', 'agendaPage.calendars', 'agendaPage.linkAnother', 'agendaPage.ours', 'agendaPage.show',
  'agendaPage.reminder', 'agendaPage.task', 'agendaPage.mayAdd', 'agendaPage.mayChange', 'agendaPage.mayRemove',
  'agendaPage.yes', 'agendaPage.no', 'agendaPage.maybe', 'agendaPage.newTitle', 'agendaPage.changeTitle',
  'agendaPage.where', 'agendaPage.day', 'agendaPage.from', 'agendaPage.to', 'agendaPage.place', 'agendaPage.notes',
  'agendaPage.repeats', 'agendaPage.removeTitle', 'agendaPage.removeText', 'agendaPage.removeConfirm',
  'agendaPage.nextWeek', 'agendaPage.previousWeek', 'agendaPage.details', 'agendaPage.views', 'agendaPage.previousMonth',
  'agendaPage.nextMonth', 'agendaPage.marked', 'linking.calendarTitle',
  'linking.calendarNote', 'linking.link', 'linking.linking', 'linking.other', 'linking.byLink', 'linking.back', 'linking.address',
  'linking.addressHelp', 'linking.server', 'linking.user', 'linking.password', 'linking.passwordHelp', 'linking.how',
  'linking.howText', 'linking.failed', 'linking.calendarNotFound', 'linking.askBot', 'linking.calendarHelp', 'linking.linked', 'linking.removeTitle', 'linking.removeText',
  'linking.unlink', 'linking.remove', 'linking.errors', 'linking.retry',
  'form.save', 'adjust.pinned', 'adjust.unpinned', 'request', 'emptyPlaceholder', 'agents',
  'whoJoins', 'takeOut', 'addAgent', 'folder', 'use', 'useNamed', 'form.removeTitle', 'form.removeConfirm',
  'things.shopping', 'things.shoppingList', 'things.note', 'things.categories', 'newFolder',
  'routinesPage.none', 'automations.none', 'offering.of', 'offering.uncounted', 'offering.changeAsk',
  'call', 'meetings', 'board.up', 'board.down', 'mainBot',
]
/** Looked up by a name that comes from the server, so they stay tables. */
const TABLES = [
  'requestNames', 'stepStatus', 'step', 'botState', 'agentState', 'refusal', 'appNotes', 'answers', 'themes', 'people.roles', 'form.shapes',
  'form.colors', 'apps', 'settingsPage.groups', 'arrival.device', 'voice.unable', 'voice.failed', 'board.columns', 'board.short', 'board.hints', 'agendaPage.yes',
  'linking.errors', 'call.states', 'meetings.every', 'things.categories', 'things.fields', 'things.ready', 'adjust.names', 'report.reasons',
  'otherTools.failed', 'background.ways', 'background.scenes', 'shop.kinds', 'shop.subjects', 'shop.listing', 'shop.levels', 'connectors.errors', 'care.fixing.parts', 'care.fixing.account', 'care.fixing.why', 'care.happened.out', 'general.problems', 'settingsSections.names', 'settingsSections.notes', 'finding.words',
  'notices.chimes', 'inside.aboutNames', 'settingsSections.about', 'ties.tell.kinds', 'ties.tell.results', 'notices.places', 'notices.missedWhy',
  'ties.tell.states', 'leaving.months', 'leaving.audioDays',
  'sites.certificate.problems', 'record.place', 'notices.linkFailed', 'notices.tieFailed', 'notices.errors', 'notices.numberErrors',
  'notices.setup.problems', 'youCard.colors',
]
/** A table of kinds whose words are asked one at a time, turned into a table for each word. */
const TURNED = new Map([
  ['things.kinds', ['name', 'add', 'change', 'title']],
  ['ready.cards', ['title', 'detail']],
  ['laterBots.bots', ['name', 'job', 'instructions']],
  ['notices.levels', ['name', 'detail']],
  ['offering.topics', ['name', 'example']],
])

/**
 * What only the pages opened from the apps say, read when one of them opens so that the first screen
 * does not pay for it.
 */
const ON_PAGES = ['appsPage', 'things', 'about', 'shelf', 'linking', 'files', 'mailPage', 'routinesPage', 'watches', 'write', 'automations', 'flows', 'form', 'usagePage', 'limits',
  'estimated', 'outOf', 'chooseBot', 'settingsPage', 'accounts', 'access', 'people', 'services', 'team', 'location', 'teamCare',
  'browser.proof', 'sharing', 'trust', 'botUse', 'deeds', 'divides', 'adjust.names', 'livePages.tabs', 'livePages.made',
  'livePages.kinds', 'livePages.pin', 'livePages.unpin', 'livePages.nothingMade', 'skills.title', 'otherTools.ownChoice', 'namedRoles', 'meanwhile',
  'flowForm.from', 'flowForm.arrivedNow', 'flowForm.arrived', 'flowForm.began', 'flowForm.read', 'flowForm.onDay',
  'general.upToDate', 'general.version', 'general.changed', 'general.changedIn', 'general.notNow', 'general.update', 'report', 'account',
  'entry', 'otherTools.install', 'otherTools.update', 'otherTools.stop', 'otherTools.enter', 'otherTools.retry', 'otherTools.failed',
  'arrival', 'door.ask', 'door.title', 'door.refused', 'payAlone.upTo', 'conversing.reply', 'conversing.drop', 'conversing.about', 'background',
  'care.server', 'care.fixing', 'care.happened', 'care.removing', 'care.restart', 'care.paused', 'care.checkup.server.fromTo',
  'general.look', 'general.ready', 'general.updating', 'general.problems', 'backup.none', 'backup.failed', 'places.proveText',
  'copies.door', 'copies.copy', 'copies.before', 'copies.checked', 'copies.sure', 'copies.leaves', 'copies.nothing', 'copies.stops', 'copies.using',
  'care.moments.before', 'care.moments.go', 'care.moments.failed', 'care.moments.going', 'care.moments.none', 'restore.askTitle', 'restore.askText', 'restore.replaces', 'restore.yes', 'restore.no',
  'finding.label', 'finding.none', 'finding.words', 'notices.levels', 'notices.chimes',
  'notices.requests', 'notices.requestsNote', 'notices.answers', 'notices.answersNote', 'notices.routines',
  'notices.routinesNote', 'notices.reminders', 'notices.remindersNote', 'notices.limit', 'notices.limitNote', 'notices.way',
  'settingsPage.languageNote', 'voice.manage', 'voice.readyShort', 'conversing.cardsShort', 'mode.helpShort',
  'notices.browser', 'notices.off', 'notices.on', 'notices.thisPhone', 'notices.test', 'notices.testing',
  'notices.arrived', 'notices.missed', 'notices.places', 'notices.missedWhy', 'notices.onTelegram', 'notices.onWhatsapp', 'notices.onApp', 'notices.notConnected', 'notices.exceptions',
  'offering.ofBot', 'offering.approval', 'offering.topics', 'offering.spends', 'offering.title', 'offering.reach',
  'offering.calm', 'offering.normal', 'offering.active', 'offering.halved', 'offering.howMany', 'offering.quiet',
  'offering.quietDetail', 'offering.quietOff', 'offering.quietFrom', 'offering.quietTo', 'profileYear', 'youCard', 'outOfOffice', 'helpDesk.title', 'helpDesk.note', 'mode.title', 'mode.help',
  'way.title', 'rules', 'deeds.title', 'inside.about', 'inside.aboutNames', 'inside.aboutNote', 'conversing.cards',
  'conversing.cardsNote', 'models.areConnected', 'models.noneConnected', 'models.connected',
  // The settings, a section for each subject.
  'settingsSections', 'notices.chimeHelp', 'way.opensHelp', 'standing', 'vault',
  'sites', 'keepEmpty', 'ties.notes', 'ties.tell', 'places.note',
  // What the screens of the settings that used to open the web say.
  'leaving', 'care.alone', 'preparing.server.change', 'preparing.server.name', 'preparing.server.help',
  'preparing.server.unnamed', 'general.selfUpdate', 'general.selfUpdateHelp', 'general.available', 'general.restart',
  'general.restartHelp', 'general.restarting', 'general.now', 'general.wait', 'general.restartAsk', 'general.atWork',
  'general.goesOn', 'general.restartText', 'general.zone', 'general.zoneAuto', 'general.zoneHelp',
  'general.current', 'general.neverLooked', 'record', 'tight', 'general.atOnce', 'general.automatic',
  'general.botsAtOnce', 'general.changeAtOnce', 'general.atOnceAsk', 'general.planFirst', 'general.planFirstHelp',
  'general.learns', 'general.learnsHelp', 'general.shortcuts', 'general.shortcutsHelp', 'general.outside',
  'general.outsideHelp', 'general.nothingRunning', 'general.runningSince', 'general.aBot', 'general.stop',
  'general.stopNamed', 'places.on', 'places.stopped', 'places.strange', 'places.strangeNote', 'places.preparing',
  'places.useElsewhere', 'places.leave', 'places.end', 'places.comeBack', 'places.enter', 'places.enterNote', 'elsewhere',
  'servers.thisOne', 'servers.here', 'servers.open', 'servers.options', 'servers.apart', 'servers.version',
  'servers.awaySince', 'servers.ofAccount', 'servers.noneToMove', 'servers.other', 'servers.add', 'servers.move', 'chatPicture.open', 'notices.connect',
  'notices.linkTelegram', 'notices.linkAgain', 'notices.linkSteps', 'notices.linkTrust', 'notices.linkFailed',
  'notices.linkNotYet', 'notices.openWhatsapp', 'notices.readyThere', 'notices.codeGone', 'notices.newCode',
  'notices.untie', 'notices.untieTitle', 'notices.untieText', 'notices.chatWith', 'notices.chatWithNumber',
  'notices.shown', 'notices.shownWhatsapp', 'notices.appShown', 'notices.errors', 'notices.numberErrors',
  'notices.appErrors', 'notices.waitingChat', 'notices.disconnect', 'notices.disconnectTitle',
  'notices.disconnectText', 'notices.disconnectNumberTitle', 'notices.disconnectNumberText', 'notices.openApp',
  'notices.tapNumber', 'notices.writeThere', 'notices.findBot', 'notices.tieFailed', 'notices.deleteBot',
  'notices.deleteThere', 'notices.setup']
/** What only the stores of the apps say: the words the web reads with its first screens stay as they were. */
const OF_THE_STORE = ['shop', 'ready.cards', 'ready.may',
  'ready.put', 'ready.putNamed', 'ready.owned', 'ready.bots', 'ready.none', 'ready.nothingNew',
  'laterBots.bots', 'connectors.add', 'connectors.errors', 'connectors.atTheComputer', 'connectors.tellComputer', 'connectors.told',
  'connectors.address', 'connectors.tools']
/** Of the flow laid out in space and of its versions, which the apps do not show: what they take cannot be carried. */
const NOT_ON_APPS = new Set(['flows.leads', 'flows.savedBy'])

async function readWords(language) {
  const first = (await load(`src/lib/words/${language}.ts`)).default
  const pages = (await load(`src/lib/words/pages/${language}.ts`)).default
  const app = (await load(`src/lib/words/app/${language}.ts`)).default
  // What the web loads only when the store opens.
  const [shop, ready] = await Promise.all(['shop', 'ready'].map(async (name) => (await load(`src/lib/words/pages/${name}-${language}.ts`)).default))
  return { ...first, ...pages, app, shop, ready }
}

const at = (words, path) => path.split('.').reduce((held, key) => held?.[key], words)

/** Every word as `name`, `kind` and what it holds. */
function flatten(words, said) {
  const found = new Map()
  const add = (path, value, table = false) => {
    if (NOT_ON_APPS.has(path)) return
    if (TURNED.has(path)) {
      const kinds = Object.entries(value)
      for (const word of TURNED.get(path)) {
        add(`${path}_${word}`, Object.fromEntries(kinds.map(([kind, one]) => [kind, one[word]])), true)
      }
      return
    }
    const name = path.replaceAll('.', '_')
    if (table || TABLES.includes(path)) found.set(name, { kind: 'table', value })
    else if (typeof value === 'string') found.set(name, { kind: 'text', value })
    else if (typeof value === 'function') found.set(name, { kind: 'formula', ...formula(value, name) })
    // A list of examples is told column by column: one list for each thing said of them.
    else if (Array.isArray(value) && value[0] && typeof value[0] === 'object') {
      for (const key of Object.keys(value[0])) found.set(`${name}_${key}`, { kind: 'list', value: value.map((one) => String(one[key])) })
    } else if (Array.isArray(value)) found.set(name, { kind: 'list', value })
    else if (value && typeof value === 'object') for (const [key, under] of Object.entries(value)) add(`${path}.${key}`, under)
    else throw new Error(`no word at ${path}`)
  }
  for (const path of said) add(path, at(words, path))
  return found
}

/** A function of the words, as a tree of the few things such functions do. Its types are already gone. */
function formula(written, name) {
  const source = `const f = ${written.toString()}`
  const fail = (node) => {
    throw new Error(`${name}: cannot carry to an app: ${source.slice(node.start, node.end)}`)
  }
  const expression = (node) => {
    switch (node.type) {
      case 'Literal':
        if (node.regex) return { pattern: node.regex.pattern }
        return typeof node.value === 'string' ? { text: node.value } : { number: node.raw }
      case 'Identifier':
        return { name: node.name }
      case 'ParenthesizedExpression':
        return { group: expression(node.expression) }
      case 'TemplateLiteral': {
        const parts = node.quasis.flatMap((quasi, at) => {
          const after = node.expressions[at]
          return after ? [{ text: quasi.value.cooked }, { show: expression(after) }] : [{ text: quasi.value.cooked }]
        })
        return { join: parts.filter((part) => part.text !== '') }
      }
      case 'ConditionalExpression':
        return { if: expression(node.test), then: expression(node.consequent), else: expression(node.alternate) }
      case 'BinaryExpression':
      case 'LogicalExpression':
        return { op: node.operator, left: expression(node.left), right: expression(node.right) }
      case 'MemberExpression':
        if (node.computed && node.object.type === 'ArrayExpression') {
          return { pick: node.object.elements.map(expression), at: expression(node.property) }
        }
        return fail(node)
      case 'CallExpression': {
        const { callee } = node
        const args = node.arguments.map(expression)
        const called = source.slice(callee.start, callee.end)
        if (called === 'String') return { show: args[0] }
        if (called === 'Math.round') return { round: args[0] }
        if (callee.type === 'MemberExpression') {
          const of = () => expression(callee.object)
          switch (callee.property.name) {
            case 'toLowerCase':
              return { lower: of() }
            case 'toUpperCase':
              return { upper: of() }
            case 'charAt':
              return args[0]?.number === '0' ? { first: of() } : fail(node)
            case 'slice':
              return args.length === 1 && args[0].number === '1' ? { rest: of() } : fail(node)
            case 'join':
              return { joined: of(), with: args[0] }
            case 'test':
              return { found: of(), in: args[0] }
            case 'toLocaleString':
              return { grouped: of(), locale: args[0] }
          }
        }
        if (callee.type === 'Identifier') return { call: called, args }
        return fail(node)
      }
      default:
        return fail(node)
    }
  }
  // One a language has no use for is written with a `_` before its name.
  const parameters = (arrow) =>
    arrow.params.map(({ name }) => name.replace(/^_/, '')).map((name) => ({ name, type: typeOf(name) }))
  const statements = (body) => {
    if (body.type !== 'BlockStatement') return [{ give: expression(body) }]
    return body.body.flatMap((statement) => {
      if (statement.type === 'ReturnStatement') return [{ give: expression(statement.argument) }]
      if (statement.type === 'IfStatement' && statement.consequent.type === 'ReturnStatement') {
        return [{ giveIf: expression(statement.test), give: expression(statement.consequent.argument) }]
      }
      if (statement.type === 'VariableDeclaration') {
        return statement.declarations.map((one) =>
          one.init.type === 'ArrowFunctionExpression'
            ? { fun: one.id.name, parameters: parameters(one.init), body: statements(one.init.body) }
            : { let: one.id.name, value: expression(one.init) },
        )
      }
      return fail(statement)
    })
  }
  const arrow = parsed(source).body[0].declarations[0].init
  return { parameters: parameters(arrow), body: statements(arrow.body) }
}

/** Built code no longer says the types: the name of the parameter does. */
const NUMBERS = new Set(['n', 'percent', 'rules', 'allowed', 'km', 'way', 'seconds', 'minutes', 'hour', 'working', 'waiting', 'days', 'pages', 'routines', 'inDays', 'added', 'removed', 'helpers', 'step', 'bytes', 'done', 'total', 'left', 'requests', 'count', 'at', 'of', 'times', 'rows', 'messages', 'files', 'people'])
const BOOLEANS = new Set(['mine', 'pressure', 'weekend', 'answers', 'near', 'today'])
const LISTS = new Set(['others', 'amounts'])
const typeOf = (name) => (NUMBERS.has(name) ? 'number' : BOOLEANS.has(name) ? 'boolean' : LISTS.has(name) ? 'list' : 'string')

/** The colours and the sizes of the letters of the web. */
function readColors() {
  const css = read('src/app.css')
  // That one rule alone: the menu gives the same names other colours, which are of it only.
  const start = css.indexOf(':root,\n.always-dark {')
  if (start < 0) throw new Error('the colours of the design system are not where they were')
  const block = css.slice(start, css.indexOf('\n}', start))
  const light = {}
  const dark = {}
  for (const [, name, value] of block.matchAll(/--([a-z-]+):\s*(light-dark\(([^)]*)\)|#[0-9a-f]+);/g)) {
    const both = value.startsWith('#') ? [value, value] : value.slice('light-dark('.length, -1).split(',').map((one) => one.trim())
    ;[light[name], dark[name]] = both
  }
  const sizes = {}
  for (const [, size, font, line] of css.matchAll(/--text-(\d+): calc\(([\d.]+)px[^\n]*\n\s*--text-\d+--line-height: calc\(([\d.]+)px/g)) {
    sizes[size] = { font: +font, line: +line }
  }
  return { light, dark, sizes, menu: readMenuColors(css) }
}

/** What the menu over a background says other colours for: over a dark one, and what a light one says on top. */
function readMenuColors(css) {
  const over = (selector) => {
    const at = css.indexOf(`\n${selector} {`)
    if (at < 0) throw new Error(`the colours of the menu are not where they were: ${selector}`)
    const rule = css.slice(at, css.indexOf('\n}', at + 1))
    return Object.fromEntries([...rule.matchAll(/--([a-z-]+):\s*(#[0-9a-f]+);/g)].map(([, name, value]) => [name, value]))
  }
  return { dark: over(":root:not([data-menu='plain']) .menu-tone"), light: over(":root[data-menu='light'] .menu-tone") }
}

/** The light that turns around who is working: the colours of its gradient and where each sits, from 0 to 1. */
function readTurning() {
  const [, stops] = /conic-gradient\(\s*from 90deg,([^)]*)\)/.exec(read('src/ui/Light.svelte'))
  const found = stops.split(',').flatMap((stop) => {
    const [color, ...at] = stop.trim().split(/\s+/)
    return at.length > 0 ? at.map((one) => [color, parseFloat(one) / 100]) : [[color]]
  })
  // The first and the last may leave their place unsaid: the two ends.
  return found.map(([color, at], index) => ({ color, at: at ?? (index === 0 ? 0 : 1) }))
}

/** The script of a Svelte component, run for the names asked of it. */
function fromComponent(path, names) {
  const script = /<script module lang="ts">([\s\S]*?)<\/script>/.exec(read(path))[1]
  const js = stripTypeScriptTypes(script.replace(/^\s*import .*$/gm, ''))
  return new Function(`${js.replace(/^\s*export /gm, '')}\nreturn { ${names.join(', ')} }`)()
}

/** Each drawing of an icon, cut in the parts that take colours of their own. */
async function readIcons() {
  const { icons } = await load('src/ui/icons.ts')
  const { more } = await load('src/ui/moreIcons.ts')
  const all = { ...icons }
  for (const [name, one] of Object.entries(more)) all[name] = one.svg
  return Object.fromEntries(
    Object.entries(all).map(([name, svg]) => {
      if (svg.includes('class="sign"')) return [name, { sign: /<path d="([^"]*)"/.exec(svg)[1] }]
      // The first path has no class and holds the parts that stand apart.
      const part = (of) => new RegExp(`<path${of && ` class="${of}"`} d="([^"]*)"`)
      return [name, { parts: part('').exec(svg)[1], body: part('body').exec(svg)[1], piece: part('piece').exec(svg)[1], mark: part('mark').exec(svg)[1] }]
    }),
  )
}

/** The words at `paths` in both languages, which have to say the same ones. */
function both(pt, en, paths) {
  const words = { pt: Object.fromEntries(flatten(pt, paths)), en: Object.fromEntries(flatten(en, paths)) }
  const missing = Object.keys(words.pt).filter((name) => !(name in words.en))
  if (missing.length > 0) throw new Error(`said in one language only: ${missing.join(', ')}`)
  return words
}

/** The kinds of things, what draws each and what its form asks, and the categories of money. */
async function readKinds(said) {
  const { SCREEN_KINDS, READY_KINDS } = await load('src/things/kinds.ts')
  const { more } = await load('src/ui/moreIcons.ts')
  const { CATEGORIES, lookOfCategory } = await load('src/things/categories.ts')
  const named = (icon) => (typeof icon === 'string' ? icon : Object.keys(more).find((name) => more[name] === icon))
  const look = ({ icon, tone }) => ({ icon: named(icon), tone })
  const kinds = Object.entries(SCREEN_KINDS).map(([key, one]) => ({ key, ...one, ...look(one) }))
  // The web tells a category by what is written, so it is asked with the word of the screen.
  const categories = CATEGORIES.map((key) => ({ key, ...look(lookOfCategory(said[key])) }))
  return { kinds, ready: READY_KINDS, categories }
}

/** The marks of companies, by the names of their files, and whose a program and an address are. */
async function readBrands() {
  const { ALSO, HOSTS } = await load('src/ui/brandNames.ts')
  const names = readdirSync(new URL('src/brands/', WEB)).filter((file) => file.endsWith('.webp'))
  return { names: names.map((file) => file.slice(0, -'.webp'.length)).sort(), aliases: ALSO, hosts: HOSTS }
}

/**
 * The store: the services of the program, what is said of each and of each skill of our own. They are
 * long, so the apps keep them as files they open with the store, not as code.
 */
async function readStore() {
  const { SERVICES, SUBJECTS, FRONT } = await load('src/shop/table.ts')
  const { LOOKS } = await load('src/skills/looks.ts')
  const { more } = await load('src/ui/moreIcons.ts')
  const named = (icon) => (typeof icon === 'string' ? icon : Object.keys(more).find((name) => more[name] === icon))
  const said = await Promise.all(
    ['pt', 'en'].map(async (language) => [
      language,
      {
        services: (await load(`src/lib/words/pages/services-${language}.ts`)).default,
        skills: JSON.parse(read(`src/lib/words/pages/store-skills-${language}.json`)),
      },
    ]),
  )
  return {
    table: { services: SERVICES, subjects: SUBJECTS, front: FRONT },
    said: Object.fromEntries(said),
    looks: Object.entries(LOOKS).map(([key, [icon, tone, mark]]) => ({ key, icon: named(icon), tone, mark })),
  }
}

/** The contract the apps speak with the server, the same the screen of the web speaks. */
function readContract() {
  const source = read('src/lib/protocol.ts')
  return { speaks: constant(source, 'CONTRACT'), least: constant(source, 'LEAST_CONTRACT') }
}

export async function readWeb() {
  const [pt, en] = await Promise.all([readWords('pt'), readWords('en')])
  const words = both(pt, en, SAID)
  const pages = both(pt, en, ON_PAGES)

  const { BODIES, EYES } = fromComponent('src/ui/Bot.svelte', ['BODIES', 'EYES'])
  const { apps } = await load('src/lib/apps.ts')
  const { circles } = await load('src/ui/circles.ts')
  const { OPENING } = await load('src/opening/motion.ts')
  const drawing = read('src/ui/Logo.svelte')
  const launcher = read('public/icon.svg')
  const tokens = {
    ...readColors(),
    icons: await readIcons(),
    contract: readContract(),
    version: (await load('version.ts')).VERSION,
    brands: await readBrands(),
    domain: (await load('service.ts')).SERVICE_DOMAIN,
    turning: readTurning(),
    bodies: BODIES,
    eyes: EYES,
    logo: circles(drawing),
    /** The side of the square the logo is drawn in. */
    logoSide: Number(/viewBox="[\d.]+ [\d.]+ ([\d.]+)/.exec(drawing)[1]),
    opening: OPENING,
    launcher: { circles: circles(launcher), background: /<rect[^>]*fill="(#[0-9a-f]+)"/.exec(launcher)[1] },
    apps: apps.map(({ key, icon, color, group, starts, advanced }) => ({ key, icon, color, group, starts: starts === true, advanced: advanced === true })),
    ...(await readKinds(pt.things.categories)),
  }
  return { words, pages, tokens, store: { ...(await readStore()), words: both(pt, en, OF_THE_STORE) } }
}

