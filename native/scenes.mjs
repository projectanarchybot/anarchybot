// The scenes of the background, taken from the web by running its own components and reading what they draw, so that
// no shape is typed twice. An app gets each as a list of paths in a frame of a fixed size, which it scales as the web
// scales its drawing: filled, centred, standing on the bottom.

import { readFileSync } from 'node:fs'
import { createRequire, registerHooks } from 'node:module'
import { fileURLToPath } from 'node:url'

const WEB = new URL('../web/', import.meta.url)
const { compile } = createRequire(new URL('package.json', WEB))('svelte/compiler')

// What a scene asks of the program, answered with what the render in hand set up.
const STUBS = {
  'lib/app.svelte': 'export const useApp = () => globalThis.sceneApp',
  'lib/arranged': 'export const listedBots = (agents) => agents',
  'choice.svelte': 'export const known = (told) => told\nexport const photoOf = () => globalThis.scenePhoto',
  // A face is drawn by the app: all that is kept is where, and whose.
  'ui/Bot.svelte': 'export default function Bot(renderer, { agent }) { renderer.push(`<bot index="${agent.index ?? ""}" color="${agent.color}"></bot>`) }',
}

registerHooks({
  resolve(specifier, context, next) {
    if (context.parentURL?.endsWith('.svelte')) {
      const stub = Object.keys(STUBS).find((end) => specifier.endsWith(`/${end}`))
      if (stub) return { url: `stub:${stub}`, shortCircuit: true }
    }
    if (specifier === 'svelte/server') return next(specifier, { ...context, parentURL: new URL('package.json', WEB).href })
    return next(specifier, context)
  },
  load(url, context, next) {
    if (url.startsWith('stub:')) return { format: 'module', source: STUBS[url.slice('stub:'.length)], shortCircuit: true }
    if (!url.endsWith('.svelte')) return next(url, context)
    const filename = fileURLToPath(url)
    const source = compile(readFileSync(filename, 'utf8'), { generate: 'server', filename }).js.code
    return { format: 'module', source, shortCircuit: true }
  },
})

/**
 * The frames: width, height, how big the things of the scene are, and whether the sky is painted. Those of a phone are
 * the ones of the web (web/src/scene/Backdrop.svelte and Chooser.svelte); the wide ones keep the same size of things
 * where the screen is wide, which scaling a narrow one would not.
 */
const FRAMES = {
  top: [390, 196, 1, true],
  head: [390, 136, 1, true],
  band: [296, 200, 1, false],
  tile: [134, 92, 0.62, true],
  wideTop: [840, 196, 1, true],
  wideHead: [840, 136, 1, true],
  wideBand: [840, 200, 1, false],
}

/** How many flowers the garden has, which are the person's bots. */
const FLOWERS = 5
const STALK = '#0e5a3a'

const read = (path) => readFileSync(new URL(path, WEB), 'utf8')
const found = (source, pattern, what) => {
  const match = pattern.exec(source)
  if (!match) throw new Error(`${what} is not where it was`)
  return match[1]
}

const round = (value) => Math.round(value * 100) / 100

/** `#rrggbb`, the name of a colour of the design system, or nothing. */
function paint(value) {
  if (!value || value === 'none') return undefined
  const named = /^var\(--([a-z]+)\)$/.exec(value)
  if (named) return named[1]
  return value.length === 4 ? `#${[...value.slice(1)].map((one) => one + one).join('')}` : value
}

/** Parent first: a point goes to `x + s * p`. */
function placed(parent, written = '') {
  let [s, x, y] = parent
  for (const [, name, values] of written.matchAll(/(translate|scale)\(([^)]*)\)/g)) {
    const [a, b = 0] = values.trim().split(/[\s,]+/).map(Number)
    if (name === 'scale') s *= a
    else {
      x += s * a
      y += s * b
    }
  }
  return [s, x, y]
}

const oval = (cx, cy, rx, ry) =>
  `M${round(cx - rx)} ${round(cy)}A${round(rx)} ${round(ry)} 0 1 0 ${round(cx + rx)} ${round(cy)}A${round(rx)} ${round(ry)} 0 1 0 ${round(cx - rx)} ${round(cy)}Z`

function box(x, y, w, h, r) {
  if (!r) return `M${round(x)} ${round(y)}h${round(w)}v${round(h)}h${round(-w)}Z`
  const corner = (dx, dy) => `a${round(r)} ${round(r)} 0 0 1 ${round(dx)} ${round(dy)}`
  return `M${round(x + r)} ${round(y)}h${round(w - 2 * r)}${corner(r, r)}v${round(h - 2 * r)}${corner(-r, r)}h${round(2 * r - w)}${corner(-r, -r)}v${round(2 * r - h)}${corner(r, -r)}Z`
}

/** The shapes of the markup a scene renders, in the order they are painted. */
function shapes(markup, petals) {
  const all = []
  const gradients = {}
  const stack = [[1, 0, 0]]
  let gradient
  let head
  const tags = markup.replaceAll(/<!--.*?-->/g, '').matchAll(/<(\/?)([a-zA-Z]+)((?:\s+[\w:-]+="[^"]*")*)\s*(\/?)>/g)
  for (const [, closing, tag, written, alone] of tags) {
    if (closing) {
      if (tag === 'g') stack.pop()
      continue
    }
    const held = Object.fromEntries([...written.matchAll(/([\w:-]+)="([^"]*)"/g)].map(([, name, value]) => [name, value]))
    const n = (name, otherwise = 0) => Number(held[name] ?? otherwise)
    const at = placed(stack.at(-1), held.transform)
    const add = (d, extra = {}) => {
      const shade = /^url\(#(.*)\)$/.exec(held.fill ?? '')?.[1]
      const stroke = paint(held.stroke)
      const color = shade ? undefined : (paint(held.fill ?? '#000000') ?? stroke)
      all.push({
        d,
        c: color,
        shade: shade ? gradients[shade] : undefined,
        a: held.opacity === undefined ? undefined : n('opacity'),
        stroke: stroke ? n('stroke-width', 1) : undefined,
        t: at[0] === 1 && !at[1] && !at[2] ? undefined : at.map(round),
        ...extra,
      })
    }
    if (tag === 'g' && !alone) stack.push(at)
    else if (tag === 'path') add(held.d)
    else if (tag === 'circle') add(oval(n('cx'), n('cy'), n('r'), n('r')))
    else if (tag === 'ellipse') add(oval(n('cx'), n('cy'), n('rx'), n('ry')))
    else if (tag === 'rect') add(box(n('x'), n('y'), n('width'), n('height'), n('rx')), held.fill?.startsWith('url(') ? { from: n('y'), to: n('y') + n('height') } : {})
    else if (tag === 'linearGradient') gradient = gradients[held.id] = []
    else if (tag === 'stop') gradient.push({ at: n('offset'), c: paint(held['stop-color']) ?? '#000000', a: n('stop-opacity', 1) })
    else if (tag === 'image') all.push({ photo: [n('width'), n('height')] })
    else if (tag === 'foreignObject') head = { x: n('x'), y: n('y'), size: n('width') }
    else if (tag === 'bot' && held.index !== '') all.push({ bot: Number(held.index), x: round(head.x), y: round(head.y), size: round(head.size) })
    // A flower with nobody: only its body, on the grid the faces are drawn on.
    else if (tag === 'bot') all.push({ d: petals, c: held.color, t: [head.size / 40, head.x, head.y].map(round) })
  }
  return all
}

/** Each head of the garden, and the stalk and the leaf drawn just before it, say which flower they are. */
function flowered(all) {
  all.forEach((shape, at) => {
    if (shape.bot === undefined) return
    for (const part of [all[at - 2], all[at - 1], shape]) {
      if (part !== shape && part?.c !== STALK) throw new Error('a flower of the garden is not a stalk, a leaf and a head')
      part.flower = shape.bot
    }
  })
  return all
}

/**
 * The scenes, in the order of the web: each with how it looks by day and by night and its shapes in each frame. The
 * garden has a second drawing, for who has no bot; a photo, the drawing for who gave none.
 */
export async function readScenes(petals) {
  const { SCENE_PARTS } = await import(new URL('src/scene/scenes.ts', WEB))
  const { render } = await import('svelte/server')
  const bots = Array.from({ length: FLOWERS }, (_, index) => ({ index, id: String(index) }))
  const rendered = (part, frame, night, agents, photo) => {
    globalThis.sceneApp = { workspace: { agents }, order: {}, assistantId: '', stateOf: () => 'resting', background: {} }
    globalThis.scenePhoto = photo
    const [w, h, u] = frame
    return shapes(render(part.default, { props: { w, h, u, night } }).body, petals)
  }
  const drawn = []
  for (const [key, load] of Object.entries(SCENE_PARTS)) {
    const part = await load()
    const each = (agents, photo) =>
      Object.fromEntries(
        [false, true].map((night) => [
          night ? 'night' : 'day',
          Object.fromEntries(Object.entries(FRAMES).map(([name, frame]) => [name, flowered(rendered(part, frame, night, agents, photo))])),
        ]),
      )
    const one = { key, looks: [false, true].map((night) => part.look(night)), shapes: each(bots, undefined) }
    if (key === 'garden') one.bare = each([], undefined)
    if (key === 'photo') one.given = each([], { url: 'photo', color: 'photo' })
    drawn.push(one)
  }
  const chosen = read('src/scene/choice.svelte.ts')
  const made = read('src/scene/photo.ts')
  const number = (name) => Number(found(made, new RegExp(`const ${name} = ([\\d_.]+)`), name).replaceAll('_', ''))
  return {
    frames: FRAMES,
    list: drawn,
    start: new Function(`return ${found(chosen, /const START: Background = (\{[^}]*\})/, 'the start of the background')}`)(),
    photo: {
      longest: number('LONGEST'),
      most: number('MOST'),
      through: number('THROUGH'),
      quiet: JSON.parse(found(made, /const QUIET = (\[[^\]]*\])/, 'QUIET')),
    },
  }
}
