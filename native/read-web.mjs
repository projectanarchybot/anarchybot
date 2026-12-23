// Reads the sources of the web into a shape that says nothing of any system.

import { readFileSync } from 'node:fs'
import { createRequire, registerHooks } from 'node:module'

const WEB = new URL('../web/', import.meta.url)
const ts = createRequire(new URL('package.json', WEB))('typescript')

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
  'requestNames', 'pill', 'refusal', 'notDelivered', 'atTime', 'onDay', 'loadingOlder', 'onlyReading',
  'conversationMenu', 'enter', 'homePage', 'requests', 'themes', 'settingsPage.groups', 'people.roles', 'form.name',
  'form.does', 'form.newAgent', 'attachments', 'authorize', 'authorizeAlways', 'authorizeTurn', 'sendingAnswer',
  'refuse', 'answers', 'goOn', 'stopHere', 'wants', 'appsPage.work', 'appsPage.note', 'appsPage.search', 'appsPage.tip',
  'appNotes', 'form.shape', 'form.color', 'form.shapes', 'form.colors', 'unreachable', 'sayNow', 'sayAfter',
  'newConversation', 'askMe', 'readBy', 'cancel', 'close', 'copy', 'copied', 'toEnd', 'emptyTitle', 'notStarted', 'tomorrow', 'app',
]
/** Looked up by a name that comes from the server, so they stay tables. */
const TABLES = ['requestNames', 'stepStatus', 'step', 'botState', 'agentState', 'refusal', 'appNotes', 'answers', 'themes', 'people.roles', 'form.shapes', 'form.colors', 'apps', 'settingsPage.groups']

async function readWords(language) {
  const first = (await load(`src/lib/words/${language}.ts`)).default
  const pages = (await load(`src/lib/words/pages/${language}.ts`)).default
  const app = (await load(`src/lib/words/app/${language}.ts`)).default
  return { ...first, ...pages, app }
}

const at = (words, path) => path.split('.').reduce((held, key) => held?.[key], words)

/** Every word as `name`, `kind` and what it holds. */
function flatten(words) {
  const found = new Map()
  const add = (path, value) => {
    const name = path.replaceAll('.', '_')
    if (TABLES.includes(path)) found.set(name, { kind: 'table', value })
    else if (typeof value === 'string') found.set(name, { kind: 'text', value })
    else if (typeof value === 'function') found.set(name, { kind: 'formula', ...formula(value, name) })
    else if (Array.isArray(value)) found.set(name, { kind: 'list', value })
    else if (value && typeof value === 'object') for (const [key, under] of Object.entries(value)) add(`${path}.${key}`, under)
    else throw new Error(`no word at ${path}`)
  }
  for (const path of SAID) add(path, at(words, path))
  return found
}

/** A function of the words, as a tree of the few things such functions do. */
function formula(written, name) {
  const source = `const f = ${written.toString()}`
  const file = ts.createSourceFile('f.ts', source, ts.ScriptTarget.Latest, true)
  const fail = (node) => {
    throw new Error(`${name}: cannot carry to an app: ${node.getText()}`)
  }
  const expression = (node) => {
    if (ts.isStringLiteralLike(node)) return { text: node.text }
    if (ts.isNumericLiteral(node)) return { number: node.text }
    if (ts.isIdentifier(node)) return { name: node.text }
    if (ts.isParenthesizedExpression(node)) return { group: expression(node.expression) }
    if (ts.isTemplateExpression(node)) {
      const parts = [{ text: node.head.text }]
      for (const span of node.templateSpans) parts.push({ show: expression(span.expression) }, { text: span.literal.text })
      return { join: parts.filter((part) => part.text !== '') }
    }
    if (ts.isConditionalExpression(node)) {
      return { if: expression(node.condition), then: expression(node.whenTrue), else: expression(node.whenFalse) }
    }
    if (ts.isBinaryExpression(node)) {
      return { op: node.operatorToken.getText(), left: expression(node.left), right: expression(node.right) }
    }
    if (ts.isElementAccessExpression(node) && ts.isArrayLiteralExpression(node.expression)) {
      return { pick: node.expression.elements.map(expression), at: expression(node.argumentExpression) }
    }
    if (ts.isCallExpression(node)) {
      const called = node.expression.getText()
      const args = node.arguments.map(expression)
      if (called === 'String') return { show: args[0] }
      if (called === 'Math.round') return { round: args[0] }
      if (ts.isPropertyAccessExpression(node.expression) && node.expression.name.text === 'toLowerCase') {
        return { lower: expression(node.expression.expression) }
      }
      if (ts.isIdentifier(node.expression)) return { call: called, args }
    }
    return fail(node)
  }
  const parameters = (arrow) =>
    arrow.parameters.map((one) => ({ name: one.name.getText(), type: one.type?.getText() ?? typeOf(one.name.getText()) }))
  const statements = (body) => {
    if (!ts.isBlock(body)) return [{ give: expression(body) }]
    return body.statements.flatMap((statement) => {
      if (ts.isReturnStatement(statement)) return [{ give: expression(statement.expression) }]
      if (ts.isIfStatement(statement) && ts.isReturnStatement(statement.thenStatement)) {
        return [{ giveIf: expression(statement.expression), give: expression(statement.thenStatement.expression) }]
      }
      if (ts.isVariableStatement(statement)) {
        return statement.declarationList.declarations.map((one) =>
          ts.isArrowFunction(one.initializer)
            ? { fun: one.name.getText(), parameters: parameters(one.initializer), body: statements(one.initializer.body) }
            : { let: one.name.getText(), value: expression(one.initializer) },
        )
      }
      return fail(statement)
    })
  }
  const arrow = file.statements[0].declarationList.declarations[0].initializer
  return { parameters: parameters(arrow), body: statements(arrow.body) }
}

/** Built code no longer says the types: the name of the parameter does. */
const NUMBERS = new Set(['n', 'seconds', 'minutes', 'hour', 'working', 'waiting', 'days', 'pages', 'routines', 'inDays', 'added', 'removed', 'helpers', 'step', 'bytes', 'done', 'total', 'left'])
const typeOf = (name) => (NUMBERS.has(name) ? 'number' : 'string')

/** The colours and the sizes of the letters of the web. */
function readColors() {
  const css = read('src/app.css')
  const block = css.slice(css.indexOf(':root,\n.always-dark {'), css.indexOf('/* What is drawn dark in both themes'))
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
  return { light, dark, sizes }
}

/** The script of a Svelte component, run for the names asked of it. */
function fromComponent(path, names) {
  const script = /<script module lang="ts">([\s\S]*?)<\/script>/.exec(read(path))[1]
  const js = ts.transpileModule(script.replace(/^\s*import .*$/gm, ''), { compilerOptions: { target: ts.ScriptTarget.ES2022 } }).outputText
  return new Function(`${js.replace(/^export .*$/gm, '')}\nreturn { ${names.join(', ')} }`)()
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
      const part = (of) => new RegExp(`<path(?: class="${of}")? d="([^"]*)"`)
      return [name, { parts: part('').exec(svg)[1], body: part('body').exec(svg)[1], piece: part('piece').exec(svg)[1], mark: part('mark').exec(svg)[1] }]
    }),
  )
}

/** The circles of a mark drawn as an svg. */
function circles(svg) {
  return [...svg.matchAll(/<circle([^>]*)\/>/g)].map(([, attributes]) => {
    const get = (name) => new RegExp(`\\b${name}="([^"]*)"`).exec(attributes)?.[1]
    return {
      x: +get('cx'),
      y: +get('cy'),
      r: +get('r'),
      stroke: get('stroke') ? +get('stroke-width') : 0,
      color: get('class')?.replace('fill-', '') ?? get('fill') ?? 'ink',
      strokeColor: get('stroke'),
    }
  })
}

export async function readWeb() {
  const [pt, en] = await Promise.all([readWords('pt'), readWords('en')])
  const words = { pt: Object.fromEntries(flatten(pt)), en: Object.fromEntries(flatten(en)) }
  const missing = Object.keys(words.pt).filter((name) => !(name in words.en))
  if (missing.length > 0) throw new Error(`said in one language only: ${missing.join(', ')}`)

  const { BODIES, EYES } = fromComponent('src/ui/Bot.svelte', ['BODIES', 'EYES'])
  const { apps } = await load('src/lib/apps.ts')
  const launcher = read('public/icon.svg')
  const tokens = {
    ...readColors(),
    icons: await readIcons(),
    bodies: BODIES,
    eyes: EYES,
    logo: circles(read('src/ui/Logo.svelte')),
    launcher: { circles: circles(launcher), background: /<rect[^>]*fill="(#[0-9a-f]+)"/.exec(launcher)[1] },
    apps: apps.map(({ key, icon, color, group }) => ({ key, icon, color, group })),
  }
  return { words, tokens }
}

