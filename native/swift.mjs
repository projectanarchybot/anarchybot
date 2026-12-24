// Writes what the iPhone reads, out of the neutral shape of `read-web.mjs`: the words and drawings for
// the package that also builds without Apple, and the colours and the reasons of the permissions for the app.

import { mkdirSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { translate } from './formula.mjs'

const HEADER = '// Made from the web by native/from-web.mjs. Never edit it here.\n\n'

// Swift writes a character by its number between braces.
const text = (value) => JSON.stringify(value).replace(/\\u([0-9a-f]{4})/g, '\\u{$1}')
const list = (values) => `[${values.map(text).join(', ')}]`

const SWIFT_TYPES = { string: 'String', number: 'Int', boolean: 'Bool' }

// A name of the web may be a word of Swift, which takes it only between backticks.
const KEYWORDS = new Set(
  'as break case catch class continue default defer do else enum extension false for func guard if import in init inout internal is let nil open operator private protocol public repeat return self static struct subscript super switch throw throws true try var where while'.split(' '),
)
const id = (name) => (KEYWORDS.has(name) ? `\`${name}\`` : name)

const takes = (parameters) => parameters.map((one) => `_ ${id(one.name)}: ${SWIFT_TYPES[one.type]}`).join(', ')

/** How the formulas of the words are written in Swift. */
const SWIFT = {
  id,
  text,
  operators: { '===': '==', '!==': '!=' },
  filled: (code) => `!(${code}).isEmpty`,
  // One list joined: a long chain of `+` takes the compiler very long to type.
  join: (parts) => `[${parts.join(', ')}].joined()`,
  show: (code) => `String(${code})`,
  divided: (left, right) => `Int((Double(${left}) / Double(${right})).rounded())`,
  round: (code) => `Int(Double(${code}).rounded())`,
  lower: (code) => `(${code}).lowercased()`,
  when: (test, then, other) => `(${test} ? ${then} : ${other})`,
  pick: (items, at) => `picked([${items}], ${at})`,
  orText: (left, right) => `either(${left}, ${right})`,
  giveIf: (test, give) => `if ${test} { return ${give} }`,
  constant: (name, value) => `let ${name} = ${value}`,
  inner: (name, parameters, body) => `func ${name}(${takes(parameters)}) -> String {\n${body}\n}`,
}

const HELPERS = `private func picked(_ items: [String], _ at: Int) -> String? { items.indices.contains(at) ? items[at] : nil }
private func either(_ first: String, _ second: String) -> String { first.isEmpty ? second : first }
`

function typeOf(word) {
  if (word.kind === 'text') return 'String'
  if (word.kind === 'list') return '[String]'
  return Object.values(word.value).some(Array.isArray) ? 'WordTable<[String]>' : 'WordTable<String>'
}

function signature(name, word) {
  if (word.kind === 'formula') return `func ${id(name)}(${takes(word.parameters)}) -> String`
  return `var ${id(name)}: ${typeOf(word)} { get }`
}

function definition(name, word) {
  if (word.kind === 'formula') return `  public ${signature(name, word)} {\n${translate(word, [], SWIFT)}\n  }`
  const head = `var ${id(name)}: ${typeOf(word)}`
  if (word.kind === 'text') return `  public ${head} { ${text(word.value)} }`
  if (word.kind === 'list') return `  public ${head} { ${list(word.value)} }`
  const entries = Object.entries(word.value).map(([key, value]) => `${text(key)}: ${Array.isArray(value) ? list(value) : text(value)}`)
  const table = entries.length > 0 ? `[${entries.join(', ')}]` : '[:]'
  // Built once, however many times it is read.
  return `  private static let table_${name}: ${typeOf(word)} = ${table}\n  public ${head} { Self.table_${name} }`
}

function words({ pt, en }) {
  const contract = Object.entries(pt).map(([name, word]) => `  ${signature(name, word)}`)
  const language = (type, said) =>
    `public struct ${type}: Words {\n  public init() {}\n${Object.entries(said)
      .map(([name, word]) => definition(name, word))
      .join('\n')}\n}\n`
  return `${HEADER}public protocol Words: Sendable {\n${contract.join('\n')}\n}\n\n${language('PtWords', pt)}\n${language('EnWords', en)}\n${HELPERS}`
}

const camel = (name) => name.replace(/-(\w)/g, (_, letter) => letter.toUpperCase())
const full = (hex) => (hex.length === 4 ? `#${[...hex.slice(1)].map((one) => one + one).join('')}` : hex)
const rgb = (hex) => `0x${full(hex).slice(1, 7)}`

const art = (one) =>
  one.sign === undefined
    ? `Art(parts: ${text(one.parts)}, body: ${text(one.body)}, piece: ${text(one.piece)}, mark: ${text(one.mark)})`
    : `Art(sign: ${text(one.sign)})`

function tokens({ sizes, turning, icons, bodies, eyes, logo, apps }) {
  const letters = Object.entries(sizes).map(([size, { font, line }]) => `  public static let s${size} = LetterSize(${font}, ${line})`)
  const eye = ([state, one]) =>
    `  ${text(state)}: Eyes(path: ${text(one.d)}, color: ${rgb(one.color)}, width: ${one.width ?? 0}, least: ${one.least === true}),`
  const dot = (one) =>
    `  MarkDot(x: ${one.x}, y: ${one.y}, radius: ${one.r}, stroke: ${one.stroke}, color: ${text(one.color === 'none' ? 'ink' : one.color)}),`
  return `${HEADER}public enum Letters {
${letters.join('\n')}
}

/** The gradient that turns around who is working, each colour at its place of the turn. */
public let turningStops: [(at: Double, color: UInt32)] = [
${turning.map((one) => `  (${one.at}, ${rgb(one.color)}),`).join('\n')}
]

public enum Icons {
${Object.entries(icons)
  .map(([name, one]) => `  public static let ${id(name)} = ${art(one)}`)
  .join('\n')}
  public static let all: [Art] = [${Object.keys(icons).map(id).join(', ')}]
}

public let botBodies: [String: String] = [
${Object.entries(bodies)
  .map(([shape, path]) => `  ${text(shape)}: ${text(path)},`)
  .join('\n')}
]

public let botEyes: [String: Eyes] = [
${Object.entries(eyes).map(eye).join('\n')}
]

public let markDots: [MarkDot] = [
${logo.map(dot).join('\n')}
]

public let appLooks: [String: AppLook] = [
${apps.map(({ key, icon, color }) => `  ${text(key)}: AppLook(icon: Icons.${id(icon)}, color: ${text(color)}),`).join('\n')}
]
`
}

const component = (hex, at) => `0x${hex.slice(at, at + 2).toUpperCase()}`
const shade = (value) => {
  const hex = full(value)
  const alpha = hex.length === 9 ? (parseInt(hex.slice(7), 16) / 255).toFixed(3) : '1.000'
  return { 'color-space': 'srgb', components: { red: component(hex, 1), green: component(hex, 3), blue: component(hex, 5), alpha } }
}
const catalog = { info: { author: 'xcode', version: 1 } }

/** Each colour of the web as a colour of the system, which is light or dark by itself. */
function colorsets({ light, dark }) {
  return Object.keys(light).map((name) => [
    `app/Colors.xcassets/${name}.colorset/Contents.json`,
    JSON.stringify({
      colors: [
        { idiom: 'universal', color: shade(light[name]) },
        { idiom: 'universal', appearances: [{ appearance: 'luminosity', value: 'dark' }], color: shade(dark[name]) },
      ],
      ...catalog,
    }),
  ])
}

function tints({ light }) {
  const names = Object.keys(light)
  return `${HEADER}import SwiftUI

/** The colours of the web, by their names there. */
enum Tint {
${names.map((name) => `  static let ${id(camel(name))} = Color(${text(name)})`).join('\n')}
}
`
}

/** The reasons the system shows when it asks a permission, which it takes from files of its own. */
function reasons({ pt, en }) {
  const asked = [
    ['NSCameraUsageDescription', 'WHY_CAMERA', 'app_whyCamera'],
    ['NSLocalNetworkUsageDescription', 'WHY_LOCAL_NETWORK', 'app_whyLocalNetwork'],
  ]
  const strings = (said) => asked.map(([key, , word]) => `${text(key)} = ${text(said[word].value)};`).join('\n') + '\n'
  return [
    ['app/Reasons.xcconfig', asked.map(([, setting, word]) => `${setting} = ${en[word].value}`).join('\n') + '\n'],
    ['app/en.lproj/InfoPlist.strings', strings(en)],
    ['app/pt.lproj/InfoPlist.strings', strings(pt)],
  ]
}

export function writeApple(out, said, held) {
  const files = [
    ['shared/Words.swift', words(said)],
    ['shared/Tokens.swift', tokens(held)],
    ['app/Tint.swift', tints(held)],
    ['app/Colors.xcassets/Contents.json', JSON.stringify(catalog)],
    ...colorsets(held),
    ...reasons(said),
  ]
  for (const [path, content] of files) {
    const to = join(out, 'apple', path)
    mkdirSync(dirname(to), { recursive: true })
    writeFileSync(to, content)
  }
}
