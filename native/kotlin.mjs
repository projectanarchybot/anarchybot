// Writes what Android reads, out of the neutral shape of `read-web.mjs`.

import { copyFileSync, mkdirSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { translate } from './formula.mjs'

const PACKAGE = 'anarchy.shared.generated'
const HEADER = `// Made from the web by native/from-web.mjs. Never edit it here.\n@file:Suppress("ktlint", "REDUNDANT_CALL_OF_CONVERSION_METHOD")\n\npackage ${PACKAGE}\n\n`

const text = (value) => JSON.stringify(value).replaceAll('$', '\\$')
const list = (values) => `listOf(${values.map(text).join(', ')})`

const KOTLIN_TYPES = { string: 'String', number: 'Int', boolean: 'Boolean', list: 'List<String>' }

// A name of the web may be a word of Kotlin, which takes it only between backticks.
const KEYWORDS = new Set(
  'as break class continue do else false for fun if in interface is null object package return super this throw true try typealias typeof val var when while'.split(' '),
)
const id = (name) => (KEYWORDS.has(name) ? `\`${name}\`` : name)

/** How the formulas of the words are written in Kotlin. */
const KOTLIN = {
  id,
  text,
  operators: { '===': '==', '!==': '!=', '??': '?:' },
  filled: (code) => `(${code}).isNotEmpty()`,
  join: (parts) => `("" + ${parts.join(' + ')})`,
  show: (code) => `(${code}).toString()`,
  divided: (left, right) => `Math.round(${left}.toDouble() / ${right}).toInt()`,
  round: (code) => `Math.round((${code}).toDouble()).toInt()`,
  lower: (code) => `(${code}).lowercase()`,
  upper: (code) => `(${code}).uppercase()`,
  first: (code) => `(${code}).take(1)`,
  rest: (code) => `(${code}).drop(1)`,
  joined: (items, between) => `(${items}).joinToString(${between})`,
  found: (pattern, code) => `Regex(${text(pattern)}).containsMatchIn(${code})`,
  grouped: (code, locale) => `java.text.NumberFormat.getIntegerInstance(java.util.Locale.forLanguageTag(${locale})).format(${code})`,
  when: (test, then, other) => `(if (${test}) ${then} else ${other})`,
  pick: (items, at) => `listOf(${items}).getOrNull(${at})`,
  orText: (left, right) => `(${left}).ifEmpty { ${right} }`,
  giveIf: (test, give) => `if (${test}) return ${give}`,
  constant: (name, value) => `val ${name} = ${value}`,
  inner: (name, parameters, body) => `fun ${name}(${takes(parameters)}): String {\n${body}\n}`,
}

function takes(parameters) {
  return parameters.map((one) => `${id(one.name)}: ${KOTLIN_TYPES[one.type]}`).join(', ')
}

function signature(name, word) {
  if (word.kind === 'text') return `val ${name}: String`
  if (word.kind === 'list') return `val ${name}: List<String>`
  if (word.kind === 'table') {
    const lists = Object.values(word.value).some(Array.isArray)
    return `val ${name}: Map<String, ${lists ? 'List<String>' : 'String'}>`
  }
  return `fun ${name}(${takes(word.parameters)}): String`
}

function definition(name, word) {
  const head = `override ${signature(name, word)}`
  if (word.kind === 'text') return `${head} = ${text(word.value)}`
  if (word.kind === 'list') return `${head} = ${list(word.value)}`
  if (word.kind === 'table') {
    const entries = Object.entries(word.value).map(([key, value]) => `${text(key)} to ${Array.isArray(value) ? list(value) : text(value)}`)
    return `${head} = mapOf(${entries.join(', ')})`
  }
  return `${head} {\n${translate(word, [], KOTLIN)}\n}`
}

/** An interface with every word, and one object for each language. */
function words(name, { pt, en }) {
  const contract = Object.entries(pt).map(([name, word]) => `    ${signature(name, word)}`)
  const language = (object, said) =>
    `object ${object} : ${name} {\n${Object.entries(said)
      .map(([name, word]) => definition(name, word))
      .join('\n\n')}\n}\n`
  return `${HEADER}interface ${name} {\n${contract.join('\n')}\n}\n\n${language(`Pt${name}`, pt)}\n${language(`En${name}`, en)}`
}

const camel = (name) => name.replace(/-(\w)/g, (_, letter) => letter.toUpperCase())
const color = (value) => `Color(0x${value.length === 9 ? value.slice(7) + value.slice(1, 7) : `ff${value.slice(1)}`})`

function colors({ light, dark, menu, sizes, turning }) {
  const names = Object.keys(light)
  const palette = (name, held) => `val ${name} = Palette(\n${names.map((one) => `    ${camel(one)} = ${color(held[one])},`).join('\n')}\n)\n`
  const letters = Object.entries(sizes).map(([size, { font, line }]) => `    val s${size} = LetterSize(${font}f, ${line}f)`)
  return `${HEADER}import androidx.compose.ui.graphics.Color

class Palette(
${names.map((one) => `    val ${camel(one)}: Color,`).join('\n')}
)

${palette('LightPalette', light)}
${palette('DarkPalette', dark)}
/** Over a background, in the light and in the dark theme: under a dark menu, and under a light one. */
${palette('DarkMenuInLight', { ...light, ...menu.dark })}
${palette('DarkMenuInDark', { ...dark, ...menu.dark })}
${palette('LightMenuInLight', { ...light, ...menu.dark, ...menu.light })}
${palette('LightMenuInDark', { ...dark, ...menu.dark, ...menu.light })}
/** In sp, so that the letters of the system make them larger. */
class LetterSize(val font: Float, val line: Float)

object LetterSizes {
${letters.join('\n')}
}

/** The gradient that turns around who is working, each colour at its place of the turn. */
val TurningStops = arrayOf(
${turning.map((one) => `    ${one.at}f to ${color(one.color)},`).join('\n')}
)
`
}

const art = (one) => (one.sign === undefined ? `Art(parts = ${text(one.parts)}, body = ${text(one.body)}, piece = ${text(one.piece)}, mark = ${text(one.mark)})` : `Art(sign = ${text(one.sign)})`)

function drawings({ icons, bodies, eyes, logo, opening, apps, kinds, ready, categories }) {
  const eye = ([state, one]) =>
    `    ${text(state)} to Eyes(${text(one.d)}, ${color(one.color.length === 4 ? `#${[...one.color.slice(1)].map((c) => c + c).join('')}` : one.color)}, ${one.width ?? 0}f, ${one.least === true})`
  return `${HEADER}import androidx.compose.ui.graphics.Color

/** An icon on a grid of 40: a sign is a thick line, an object a body with one dark piece. */
class Art(val sign: String? = null, val parts: String = "", val body: String = "", val piece: String = "", val mark: String = "")

object Icons {
${Object.entries(icons)
  .map(([name, one]) => `    val ${id(name)} = ${art(one)}`)
  .join('\n')}
}

class Eyes(val path: String, val color: Color, val width: Float, val least: Boolean)

val Bodies = mapOf(
${Object.entries(bodies)
  .map(([shape, path]) => `    ${text(shape)} to ${text(path)},`)
  .join('\n')}
)

val EyesByState = mapOf(
${Object.entries(eyes).map(eye).join(',\n')},
)

class Dot(val x: Float, val y: Float, val radius: Float, val stroke: Float, val color: String)

val MarkDots = listOf(
${logo.map((one) => `    Dot(${one.x}f, ${one.y}f, ${one.r}f, ${one.stroke}f, ${text(one.color === 'none' ? 'ink' : one.color)}),`).join('\n')}
)

/** What the opening of the app is made of, as web/src/opening/motion.ts has it. */
object OpeningValues {
    /** The side of the logo on a phone, in dp. */
    const val SIDE = ${opening.side.narrow}f
    const val DURATION = ${opening.duration}
    const val FADE = ${opening.fade}
    const val PATIENCE = ${opening.patience}
    const val BEAT = ${opening.beat}
    const val NEXT = ${opening.next}
    const val GROWTH = ${opening.growth}f
    const val KEPT = ${opening.kept}f
    const val TURNED = ${opening.turned}f
    const val THINNING = ${opening.thinning}f
    const val THINNEST = ${opening.thinnest}f
    const val BEYOND = ${opening.beyond}f
    val curve = floatArrayOf(${opening.curve.map((one) => `${one}f`).join(', ')})
    val aims = floatArrayOf(${opening.aims.map((one) => `${one}f`).join(', ')})
}

class AppLook(val icon: Art, val color: String, val group: String, val starts: Boolean, val advanced: Boolean)

/** In the order of the web, which is the order of the menu before the person gives one. */
val AppLooks = mapOf(
${apps
  .map(({ key, icon, color: tone, group, starts, advanced }) => `    ${text(key)} to AppLook(Icons.${id(icon)}, ${text(tone)}, ${text(group)}, ${starts}, ${advanced}),`)
  .join('\n')}
)

class FormField(val name: String, val type: String, val needed: Boolean)

class KindLook(
    val icon: Art,
    val tone: String,
    val fields: List<FormField>,
    val day: String?,
    val insists: Boolean,
    val rings: Boolean,
)

val Kinds = mapOf(
${kinds
  .map(({ key, icon, tone, fields, day, insists, rings }) => {
    const asked = fields.map((one) => `FormField(${text(one.name)}, ${text(one.type)}, ${one.needed === true})`).join(', ')
    return `    ${text(key)} to KindLook(Icons.${id(icon)}, ${text(tone)}, listOf<FormField>(${asked}), ${day ? text(day) : 'null'}, ${insists === true}, ${rings === true}),`
  })
  .join('\n')}
)

/** The lists that come ready, in the order they are shown. */
val ReadyKinds = ${list(ready)}

class CategoryLook(val key: String, val icon: Art, val tone: String)

val Categories = listOf(
${categories.map((one) => `    CategoryLook(${text(one.key)}, Icons.${id(one.icon)}, ${text(one.tone)}),`).join('\n')}
)
`
}

const ring = ({ x, y, r }) => `M${x - r},${y}a${r},${r} 0 1,0 ${2 * r},0a${r},${r} 0 1,0 ${-2 * r},0z`

/** How far the circles of the mark reach, side to side or top to bottom, whichever is more. */
function span(circles) {
  const reach = (at) => circles.map((one) => [at(one) - one.r - one.stroke / 2, at(one) + one.r + one.stroke / 2])
  const sides = [reach((one) => one.x), reach((one) => one.y)].map((ends) => ({
    from: Math.min(...ends.map(([from]) => from)),
    to: Math.max(...ends.map(([, to]) => to)),
  }))
  return { x: sides[0], y: sides[1], most: Math.max(...sides.map(({ from, to }) => to - from)) }
}

/**
 * The circles of the mark as a vector, with a size of `of` dp and the drawing filling `filled` of it. `shared` is for
 * one that not both apps draw, each being linted with them all.
 */
function mark(circles, of, filled, paint, shared = false) {
  const { x, y, most } = span(circles)
  const scale = filled / most
  const moved = (side, from, to) => (side - (to - from) * scale) / 2 - from * scale
  const paths = circles.map((one) =>
    one.stroke
      ? `        <path android:pathData="${ring(one)}" android:strokeWidth="${one.stroke}" android:strokeColor="${paint(one.strokeColor)}" />`
      : `        <path android:pathData="${ring(one)}" android:fillColor="${paint(one.color)}" />`,
  )
  const ignored = shared ? ' xmlns:tools="http://schemas.android.com/tools" tools:ignore="UnusedResources"' : ''
  return `<vector xmlns:android="http://schemas.android.com/apk/res/android"${ignored} android:width="${of}dp" android:height="${of}dp" android:viewportWidth="${of}" android:viewportHeight="${of}">
    <group android:scaleX="${scale}" android:scaleY="${scale}" android:translateX="${moved(of, x.from, x.to)}" android:translateY="${moved(of, y.from, y.to)}">
${paths.join('\n')}
    </group>
</vector>
`
}

/**
 * Names for what only a resource may name. The system reads them in its language. Each of the two apps
 * uses some of them and is linted with them all.
 */
function strings(names) {
  const escaped = (value) => value.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replace(/[\\'"]/g, '\\$&')
  const lines = names.map(([name, word]) => `    <string name="${name}">${escaped(word.value)}</string>`)
  return `<resources xmlns:tools="http://schemas.android.com/tools" tools:ignore="UnusedResources">\n${lines.join('\n')}\n</resources>\n`
}

/** What the apps say under any of `groups`, named without the `app_` in front. */
const inside = (said, ...groups) =>
  Object.entries(said)
    .filter(([name]) => groups.some((group) => name.startsWith(`app_${group}_`)))
    .map(([name, word]) => [name.slice('app_'.length), word])

/** The names and the lines the system shows in its list of widgets. */
const widgetNames = (said) => strings(inside(said, 'widgetName', 'widgetAbout'))

/** The names of the cards of the watch on its face. */
const watchNames = (said) => strings(inside(said, 'watch_label'))

/** The names of the shortcuts of the icon. */
const shortcutNames = (said) =>
  strings([['shortcut_new', said.newConversation], ['shortcut_talk', said.talk], ['shortcut_waits', said.app_waits]])

/** The canvas of the icon of the opening of the system, which it shows at this size. */
const SPLASH = 288

function resources({ launcher: { circles, background }, logo, logoSide, opening, light, dark }, { pt, en }) {
  const white = () => '#ffffff'
  // The logo at the very size the screen of the app goes on showing it, in the middle.
  const splash = (colors) =>
    mark(logo, SPLASH, (span(logo).most * opening.side.narrow) / logoSide, (name) => colors[name === 'currentColor' ? 'ink' : name], true)
  return {
    'values/widget_names.xml': widgetNames(en),
    'values-pt/widget_names.xml': widgetNames(pt),
    'values/shortcut_names.xml': shortcutNames(en),
    'values-pt/shortcut_names.xml': shortcutNames(pt),
    'values/watch_names.xml': watchNames(en),
    'values-pt/watch_names.xml': watchNames(pt),
    'values/launcher.xml': `<resources>\n    <color name="launcher_background">${background}</color>\n</resources>\n`,
    'drawable/opening_mark.xml': splash(light),
    'drawable-night/opening_mark.xml': splash(dark),
    'drawable/launcher_front.xml': mark(circles, 108, 56, (held) => held),
    'drawable/launcher_one_color.xml': mark(circles, 108, 56, white),
    'drawable/notice_mark.xml': mark(circles, 24, 22, white),
    'mipmap-anydpi/launcher.xml': `<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@color/launcher_background" />
    <foreground android:drawable="@drawable/launcher_front" />
    <monochrome android:drawable="@drawable/launcher_one_color" />
</adaptive-icon>
`,
  }
}

const contract = ({ speaks, least }) =>
  `${HEADER}object Contract {\n    const val SPEAKS = ${speaks}\n    const val LEAST = ${least}\n}\n`

// A name of a resource takes no dash.
const picture = (name) => `brand_${name.replaceAll('-', '_')}`

const table = (held) =>
  `mapOf(\n${Object.entries(held)
    .map(([key, value]) => `    ${text(key)} to ${text(value)},`)
    .join('\n')}\n)`

const brands = ({ names, aliases, hosts }) => `${HEADER}import anarchy.shared.R

/** The picture of each mark of a company, by the name of its file in the web. */
val BrandPictures = mapOf(
${names.map((name) => `    ${text(name)} to R.drawable.${picture(name)},`).join('\n')}
)

val BrandAliases = ${table(aliases)}

val BrandHosts = ${table(hosts)}
`

const looks = (held) => `${HEADER}class SkillLook(val icon: Art, val tone: String, val mark: String)

/** How each skill of our own is drawn in the store, by its key. */
val SkillLooks = mapOf(
${held.map(({ key, icon, tone, mark }) => `    ${text(key)} to SkillLook(Icons.${id(icon)}, ${text(tone)}, ${text(mark)}),`).join('\n')}
)
`

const service = (domain) =>
  `${HEADER}object Service {\n    const val DOMAIN = ${text(domain)}\n}\n`

/** How each scene looks, by day and then by night, what the person has before choosing, and the frames. */
function scenes({ frames, list: drawn, start, photo }) {
  const look = ({ sky, menu, end, light, ink }) =>
    `SceneLook(${color(sky[0])}, ${color(sky[1])}, ${color(menu)}, ${color(end ?? menu)}, ${light === true}, ${color(ink)})`
  return `${HEADER}import androidx.compose.ui.graphics.Color

class SceneLook(val skyTop: Color, val skyFoot: Color, val menu: Color, val end: Color, val light: Boolean, val ink: Color)

/** In the order in which they change by the day. */
val SceneLooks: Map<String, List<SceneLook>> = linkedMapOf(
${drawn.map((one) => `    ${text(one.key)} to listOf(${one.looks.map(look).join(', ')}),`).join('\n')}
)

class SceneFrame(val width: Float, val height: Float, val sky: Boolean)

val SceneFrames = mapOf(
${Object.entries(frames)
  .map(([name, [width, height, , sky]]) => `    ${text(name)} to SceneFrame(${width}f, ${height}f, ${sky}),`)
  .join('\n')}
)

/** What a person has before they choose. */
object SceneStart {
    const val WAY = ${text(start.way)}
    const val SCENE = ${text(start.scene)}
    const val HOUR = ${start.hour}
    const val DAILY = ${start.daily}
    const val PLAIN = ${start.plain}
}

/** What a photo is made to before it leaves the device, and how its colour for the menu is worked out. */
object PhotoLimits {
    const val LONGEST = ${photo.longest}
    const val MOST = ${photo.most}
    const val THROUGH = ${photo.through}f
    val quiet = intArrayOf(${photo.quiet.join(', ')})
}
`
}

export function writeAndroid(out, said, pages, tokens, store) {
  const write = (path, content) => {
    mkdirSync(dirname(join(out, path)), { recursive: true })
    writeFileSync(join(out, path), content)
  }
  write('kotlin/anarchy/shared/generated/Words.kt', words('Words', said))
  const all = (language) => ({ ...pages[language], ...store.words[language] })
  write('kotlin/anarchy/shared/generated/PageWords.kt', words('PageWords', { pt: all('pt'), en: all('en') }))
  write('kotlin/anarchy/shared/generated/Colors.kt', colors(tokens))
  write('kotlin/anarchy/shared/generated/Drawings.kt', drawings(tokens))
  write('kotlin/anarchy/shared/generated/Contract.kt', contract(tokens.contract))
  write('kotlin/anarchy/shared/generated/Service.kt', service(tokens.domain))
  write('kotlin/anarchy/shared/generated/Brands.kt', brands(tokens.brands))
  write('kotlin/anarchy/shared/generated/Scenes.kt', scenes(tokens.scenes))
  // The shapes are a resource and not code: there are thousands of them, read only when a scene is drawn.
  const shapes = tokens.scenes.list.map(({ key, shapes, bare, given }) => [key, { shapes, bare, given }])
  write('res/raw/scenes.json', JSON.stringify(Object.fromEntries(shapes)))
  // The files the companies published, as the web shows them, at the one size they have.
  mkdirSync(join(out, 'res/drawable-nodpi'), { recursive: true })
  for (const name of tokens.brands.names) {
    copyFileSync(new URL(`../web/src/brands/${name}.webp`, import.meta.url), join(out, `res/drawable-nodpi/${picture(name)}.webp`))
  }
  for (const [path, content] of Object.entries(resources(tokens, said))) write(`res/${path}`, content)
  // Packed by the build, and opened only with the store.
  write('res/raw/store_table.json', JSON.stringify(store.table))
  for (const [language, held] of Object.entries(store.said)) write(`res/raw/store_${language}.json`, JSON.stringify(held))
  write('kotlin/anarchy/shared/generated/Store.kt', looks(store.looks))
}
