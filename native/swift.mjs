// Writes what the iPhone reads, out of the neutral shape of `read-web.mjs`: the words and drawings for
// the package that also builds without Apple, and the colours and the reasons of the permissions for the app.

import { copyFileSync, mkdirSync, readdirSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { crc32, deflateSync } from 'node:zlib'
import { translate } from './formula.mjs'

const HEADER = '// Made from the web by native/from-web.mjs. Never edit it here.\n\n'

// Swift writes a character by its number between braces.
const text = (value) => JSON.stringify(value).replace(/\\u([0-9a-f]{4})/g, '\\u{$1}')
const list = (values) => `[${values.map(text).join(', ')}]`

const SWIFT_TYPES = { string: 'String', number: 'Int', boolean: 'Bool', list: '[String]' }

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
  upper: (code) => `(${code}).uppercased()`,
  first: (code) => `String((${code}).prefix(1))`,
  rest: (code) => `String((${code}).dropFirst())`,
  joined: (items, between) => `(${items}).joined(separator: ${between})`,
  found: (pattern, code) => `((${code}).range(of: ${text(pattern)}, options: .regularExpression) != nil)`,
  grouped: (code, locale) => `(${code}).formatted(.number.locale(Locale(identifier: ${locale})))`,
  when: (test, then, other) => `(${test} ? ${then} : ${other})`,
  pick: (items, at) => `picked([${items}], ${at})`,
  orText: (left, right) => `either(${left}, ${right})`,
  giveIf: (test, give) => `if ${test} { return ${give} }`,
  constant: (name, value) => `let ${name} = ${value}`,
  inner: (name, parameters, body) => `func ${name}(${takes(parameters)}) -> String {\n${body}\n}`,
}

const HELPERS = `func picked(_ items: [String], _ at: Int) -> String? { items.indices.contains(at) ? items[at] : nil }
func either(_ first: String, _ second: String) -> String { first.isEmpty ? second : first }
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

/** A protocol with every word, and one type for each language. */
function words(protocol, { pt, en }, helpers = '') {
  const contract = Object.entries(pt).map(([name, word]) => `  ${signature(name, word)}`)
  const language = (type, said) =>
    `public struct ${type}: ${protocol} {\n  public init() {}\n${Object.entries(said)
      .map(([name, word]) => definition(name, word))
      .join('\n')}\n}\n`
  return `${HEADER}import Foundation\n\npublic protocol ${protocol}: Sendable {\n${contract.join('\n')}\n}\n\n${language(`Pt${protocol}`, pt)}\n${language(`En${protocol}`, en)}\n${helpers}`
}

const camel = (name) => name.replace(/-(\w)/g, (_, letter) => letter.toUpperCase())
const full = (hex) => (hex.length === 4 ? `#${[...hex.slice(1)].map((one) => one + one).join('')}` : hex)
const rgb = (hex) => `0x${full(hex).slice(1, 7)}`

const art = (one) =>
  one.sign === undefined
    ? `Art(parts: ${text(one.parts)}, body: ${text(one.body)}, piece: ${text(one.piece)}, mark: ${text(one.mark)})`
    : `Art(sign: ${text(one.sign)})`

function tokens({ sizes, icons, bodies, eyes, logo, apps, domain, opening, kinds, ready, categories, contract, brands }) {
  const letters = Object.entries(sizes).map(([size, { font, line }]) => `  public static let s${size} = LetterSize(${font}, ${line})`)
  const eye = ([state, one]) =>
    `  ${text(state)}: Eyes(path: ${text(one.d)}, color: ${rgb(one.color)}, width: ${one.width ?? 0}, least: ${one.least === true}),`
  const dot = (one) =>
    `  MarkDot(x: ${one.x}, y: ${one.y}, radius: ${one.r}, stroke: ${one.stroke}, color: ${text(one.color === 'none' ? 'ink' : one.color)}),`
  const named = (table) => `[${Object.entries(table).map(([key, value]) => `${text(key)}: ${text(value)}`).join(', ')}]`
  return `${HEADER}/** Where the accounts are, from the server's own source. */
public let serviceDomain = ${text(domain)}

/** The contract this app speaks with the server, and the oldest one of a server it takes. */
public enum Contract {
  public static let speaks = ${contract.speaks}
  public static let least = ${contract.least}
}

public enum Letters {
${letters.join('\n')}
}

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

/** What the opening of the app is made of, as web/src/opening/motion.ts has it. */
public enum OpeningValues {
  public static let side = ${opening.side.narrow}.0
${['duration', 'fade', 'patience', 'beat', 'next', 'growth', 'kept', 'turned', 'thinning', 'thinnest', 'beyond']
  .map((name) => `  public static let ${name}: Double = ${opening[name]}`)
  .join('\n')}
  public static let curve: [Double] = [${opening.curve.join(', ')}]
  public static let aims: [Double] = [${opening.aims.join(', ')}]
}

/** The marks of companies, by the names of their files, and whose a program and an address are. */
public let brandNames: [String] = ${list(brands.names)}
public let brandAliases: [String: String] = ${named(brands.aliases)}
public let brandHosts: [String: String] = ${named(brands.hosts)}

public let markDots: [MarkDot] = [
${logo.map(dot).join('\n')}
]

public let appLooks: [String: AppLook] = [
${apps.map(appLook).join('\n')}
]

/** The apps in the order of the web, which the menu keeps. */
public let appOrder: [String] = ${list(apps.map((one) => one.key))}

/** The kinds of things: what draws each and what its form asks. */
public let thingKinds: [String: KindLook] = [
${kinds.map(kind).join('\n')}
]

/** The lists that come ready, in the order they are shown. */
public let readyKinds: [String] = ${list(ready)}

public let categoryLooks: [CategoryLook] = [
${categories.map((one) => `  CategoryLook(key: ${text(one.key)}, icon: Icons.${id(one.icon)}, tone: ${text(one.tone)}),`).join('\n')}
]
`
}

function appLook({ key, icon, color, group, starts, advanced }) {
  const look = `icon: Icons.${id(icon)}, color: ${text(color)}, group: ${text(group ?? '')}`
  return `  ${text(key)}: AppLook(${look}, starts: ${starts}, advanced: ${advanced}),`
}

function looks(held) {
  const one = ({ key, icon, tone, mark }) =>
    `  ${text(key)}: SkillLook(icon: Icons.${id(icon)}, tone: ${text(tone)}, mark: ${text(mark)}),`
  return `${HEADER}/** How each skill of our own is drawn in the store, by its key. */
public let skillLooks: [String: SkillLook] = [
${held.map(one).join('\n')}
]
`
}

function kind({ key, icon, tone, fields, day, insists, rings }) {
  const asked = fields.map((one) => `FormField(name: ${text(one.name)}, type: ${text(one.type)})`).join(', ')
  const look = `icon: Icons.${id(icon)}, tone: ${text(tone)}, fields: [${asked}]`
  return `  ${text(key)}: KindLook(${look}, day: ${day ? text(day) : 'nil'}, insists: ${insists === true}, rings: ${rings === true}),`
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
    `app/Assets.xcassets/${name}.colorset/Contents.json`,
    JSON.stringify({
      colors: [
        { idiom: 'universal', color: shade(light[name]) },
        { idiom: 'universal', appearances: [{ appearance: 'luminosity', value: 'dark' }], color: shade(dark[name]) },
      ],
      ...catalog,
    }),
  ])
}

function tints({ light, turning }) {
  const names = Object.keys(light)
  return `${HEADER}import SwiftUI

/** The colours of the web, by their names there. */
enum Tint {
${names.map((name) => `  static let ${id(camel(name))} = Color(${text(name)})`).join('\n')}
}

/** The gradient that turns around who is working, each colour at its place of the turn. */
let turningStops: [Gradient.Stop] = [
${turning.map((one) => `  Gradient.Stop(color: Color(hex: ${rgb(one.color)}), location: ${one.at}),`).join('\n')}
]
`
}

const channels = (hex) => [1, 3, 5].map((at) => parseInt(full(hex).slice(at, at + 2), 16))

function chunk(type, data) {
  const body = Buffer.concat([Buffer.from(type), data])
  const around = Buffer.alloc(8)
  around.writeUInt32BE(data.length, 0)
  around.writeUInt32BE(crc32(body), 4)
  return Buffer.concat([around.subarray(0, 4), body, around.subarray(4)])
}

/**
 * The picture of the app: the drawing of `web/public/icon.svg`, whose side is 96, square to the edges and
 * without transparency, as the system asks. It cuts the corners itself.
 */
function icon({ circles, background }) {
  const side = 1024
  const unit = side / 96
  const dots = circles.map((one) => ({
    x: one.x * unit,
    y: one.y * unit,
    radius: one.r * unit,
    ring: (one.stroke * unit) / 2,
    ink: channels(one.stroke ? one.strokeColor : one.color),
  }))
  const back = channels(background)
  // Each line begins with the number of its filter, which is none.
  const pixels = Buffer.alloc((side * 3 + 1) * side)
  for (let y = 0; y < side; y++) {
    for (let x = 0; x < side; x++) {
      const seen = [...back]
      for (const dot of dots) {
        const far = Math.hypot(x + 0.5 - dot.x, y + 0.5 - dot.y)
        const inside = dot.ring ? dot.ring - Math.abs(far - dot.radius) : dot.radius - far
        // Half a pixel on each side of an edge, so that it is not jagged.
        const cover = Math.min(1, Math.max(0, inside + 0.5))
        if (cover > 0) for (let at = 0; at < 3; at++) seen[at] += (dot.ink[at] - seen[at]) * cover
      }
      pixels.set(seen.map(Math.round), y * (side * 3 + 1) + 1 + x * 3)
    }
  }
  const header = Buffer.alloc(13)
  header.writeUInt32BE(side, 0)
  header.writeUInt32BE(side, 4)
  // Eight bits of red, green and blue.
  header.set([8, 2], 8)
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk('IHDR', header),
    chunk('IDAT', deflateSync(pixels)),
    chunk('IEND', Buffer.alloc(0)),
  ])
}

/** The reasons the system shows when it asks a permission, which it takes from files of its own. */
function reasons({ pt, en }, version) {
  const asked = [
    ['NSCameraUsageDescription', 'WHY_CAMERA', 'app_whyCamera'],
    ['NSFaceIDUsageDescription', 'WHY_FACE_ID', 'app_whyFaceID'],
    ['NSLocalNetworkUsageDescription', 'WHY_LOCAL_NETWORK', 'app_whyLocalNetwork'],
    ['NSLocationWhenInUseUsageDescription', 'WHY_LOCATION', 'app_whyLocation'],
    ['NSMicrophoneUsageDescription', 'WHY_MICROPHONE', 'app_whyMicrophone'],
  ]
  const strings = (said) => asked.map(([key, , word]) => `${text(key)} = ${text(said[word].value)};`).join('\n') + '\n'
  return [
    [
      'app/Build.xcconfig',
      // The number of the release, which the app and its widgets are held to.
      [`MARKETING_VERSION = ${version}`, ...asked.map(([, setting, word]) => `${setting} = ${en[word].value}`)].join('\n') + '\n',
    ],
    ['app/en.lproj/InfoPlist.strings', strings(en)],
    ['app/pt.lproj/InfoPlist.strings', strings(pt)],
  ]
}

/** The titles the system shows of the widgets and of what they ask, which it takes from files of its own. */
/** The words of the shortcuts, as `ios/App/Sources/Shortcuts.swift` has them. */
const SPOKEN = ['app_talkToBot', 'newConversation', 'app_addToList', 'app_noteSpending', 'app_seeWaiting']

function titles(languages) {
  return Object.entries(languages).flatMap(([language, said]) => {
    const lines = Object.entries(said)
      .filter(([name, word]) => /^(app_|call_phone$|newConversation$)/.test(name) && word.kind === 'text')
      .map(([name, word]) => `${text(name)} = ${text(word.value)};`)
    // What is said to Siri names the app; the English words are those written in the code.
    const phrases = SPOKEN.map((name) => {
      const spoken = (words) => `${words[name].value} ${language === 'pt' ? 'no' : 'in'} \${applicationName}`
      const english = `${languages.en[name].value} in \${applicationName}`
      return `${text(english)} = ${text(spoken(said))};`
    })
    return [
      [`app/${language}.lproj/Localizable.strings`, lines.join('\n') + '\n'],
      [`app/${language}.lproj/AppShortcuts.strings`, phrases.join('\n') + '\n'],
    ]
  })
}

/**
 * How the scenes of the background look, their frames, what the person has before choosing and what a photo is
 * made to. Their shapes are apart, in a file of the app: there are thousands, read only when one is drawn.
 */
function scenes({ menu, scenes: { frames, list: drawn, start, photo } }) {
  const look = ({ sky, menu, end, light, ink }) =>
    `SceneLook(${rgb(sky[0])}, ${rgb(sky[1])}, menu: ${rgb(menu)}, end: ${rgb(end ?? menu)}, light: ${light === true}, ink: ${rgb(ink)})`
  const tones = (values) => `[${Object.entries(values).map(([name, value]) => `${text(name)}: ${text(value)}`).join(', ')}]`
  return `${HEADER}/** In the order in which they change by the day. */
public let sceneLooks: WordTable<[SceneLook]> = [
${drawn.map((one) => `  ${text(one.key)}: [${one.looks.map(look).join(', ')}],`).join('\n')}
]

public let sceneFrames: WordTable<SceneFrame> = [
${Object.entries(frames)
  .map(([name, [width, height, , sky]]) => `  ${text(name)}: SceneFrame(width: ${width}, height: ${height}, sky: ${sky}),`)
  .join('\n')}
]

/** The colours of what is written over a background: over a dark menu, and over a light one. */
public let darkMenuTones: [String: String] = ${tones(menu.dark)}
public let lightMenuTones: [String: String] = ${tones({ ...menu.dark, ...menu.light })}

public enum SceneStart {
  public static let way = ${text(start.way)}
  public static let scene = ${text(start.scene)}
  public static let hour = ${start.hour}
  public static let daily = ${start.daily}
  public static let plain = ${start.plain}
}

public enum PhotoLimits {
  public static let longest = ${photo.longest}
  public static let most = ${photo.most}
  public static let through = ${photo.through}
  public static let quiet: UInt32 = 0x${photo.quiet.map((part) => part.toString(16).padStart(2, '0')).join('').toUpperCase()}
}
`
}

const shapesOf = ({ list: drawn }) =>
  JSON.stringify(Object.fromEntries(drawn.map(({ key, shapes, bare, given }) => [key, { shapes, bare, given }])))

export function writeApple(out, said, pages, held, store) {
  const all = (language) => ({ ...pages[language], ...store.words[language] })
  const files = [
    ['shared/Words.swift', words('Words', said, HELPERS)],
    // Apart from those of the first screen, as on the web: they are of what opens later.
    ['shared/PageWords.swift', words('PageWords', { pt: all('pt'), en: all('en') })],
    ['shared/SkillLooks.swift', looks(store.looks)],
    // Bundled, and read only when the store opens.
    ['app/store_table.json', JSON.stringify(store.table)],
    ...Object.entries(store.said).map(([language, held]) => [`app/store_${language}.json`, JSON.stringify(held)]),
    ['shared/Tokens.swift', tokens(held)],
    ['app/Tint.swift', tints(held)],
    ['app/Assets.xcassets/Contents.json', JSON.stringify(catalog)],
    [
      'app/Assets.xcassets/AppIcon.appiconset/Contents.json',
      JSON.stringify({ images: [{ idiom: 'universal', platform: 'ios', size: '1024x1024', filename: 'icon.png' }], ...catalog }),
    ],
    ['app/Assets.xcassets/AppIcon.appiconset/icon.png', icon(held.launcher)],
    ...colorsets(held),
    ...reasons(said, held.version),
    ...titles(said),
    ['shared/SceneLooks.swift', scenes(held)],
    ['app/scenes.json', shapesOf(held.scenes)],
  ]
  for (const [path, content] of files) {
    const to = join(out, 'apple', path)
    mkdirSync(dirname(to), { recursive: true })
    writeFileSync(to, content)
  }
  // The marks as their companies published them, the same files the web shows.
  mkdirSync(join(out, 'apple/app/Brands'), { recursive: true })
  for (const name of held.brands.names) {
    copyFileSync(new URL(`../web/src/brands/${name}.webp`, import.meta.url), join(out, `apple/app/Brands/brand_${name}.webp`))
  }
  // Those of the services of the store, named apart from those of the programs.
  const ofTheStore = new URL('../web/src/brands/store/', import.meta.url)
  for (const file of readdirSync(ofTheStore).filter((one) => one.endsWith('.webp'))) {
    copyFileSync(new URL(file, ofTheStore), join(out, `apple/app/Brands/brand_store-${file}`))
  }
}
