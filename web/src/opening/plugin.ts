// The build writes the opening into the page, from the drawing of the logo: the logo is there from the first paint,
// before any script of the app. Its styles go with those of the program, since the page takes none of its own.

import { readFileSync } from 'node:fs'
import type { Plugin } from 'vite'
import { circles } from '../ui/circles'
import { LOGO } from './size'

/** The longest a part of the program takes before the logo shows that something is going on, in milliseconds. */
const PATIENCE = 400
/** How long one ball takes to grow and come back, and how long after the one at its left it does. */
const BEAT = 1000
const NEXT = 110

const STYLE = 'virtual:opening.css'

function drawn() {
  const svg = readFileSync(new URL('../ui/Logo.svelte', import.meta.url), 'utf8')
  const [left = 0, top = 0, side = 0] = /viewBox="([^"]*)"/.exec(svg)?.[1]?.split(' ').map(Number) ?? []
  const all = circles(svg)
  const ring = all.find((one) => one.stroke > 0)
  if (!ring) throw new Error('the logo has no empty ring')
  return { ring, balls: all.filter((one) => one !== ring), middle: { x: left + side / 2, y: top + side / 2 }, side }
}

/** The ring first and the balls after it, in the order of the logo, under the two layers that open. */
function markup(): string {
  const balls = '<i class="ball"></i>'.repeat(drawn().balls.length)
  return `<div id="opening" aria-hidden="true"><i class="ink"></i><i class="cover"></i><i class="ring"></i>${balls}</div>`
}

function style(): string {
  const { ring, balls, middle, side } = drawn()
  /** A circle of the logo, in units of its drawing, in the middle of the screen. */
  const at = (x: number, y: number, r: number) => `
  left: calc(50% + var(--unit) * ${x - r - middle.x});
  top: calc(50% + var(--unit) * ${y - r - middle.y});
  width: calc(var(--unit) * ${2 * r});
  height: calc(var(--unit) * ${2 * r});`
  // From left to right.
  const turns = balls.map((one) => one.x).toSorted((a, b) => a - b)
  const each = balls.map(
    (one, index) => `
#opening > .ball:nth-of-type(${index + 4}) {${at(one.x, one.y, one.r)}
  background: var(--${one.color});
  animation-delay: ${PATIENCE + turns.indexOf(one.x) * NEXT}ms;
}`,
  )
  return `
#opening {
  --unit: calc(${LOGO.narrow}px / ${side});
  position: fixed;
  inset: 0;
  z-index: 100;
  overflow: hidden;
  /* A touch or a key goes to the app under it: nothing waits for the opening. */
  pointer-events: none;
}
@media (width >= 820px) {
  #opening {
    --unit: calc(${LOGO.wide}px / ${side});
  }
}
/* A page loaded again in the same tab just appears. */
:root[data-opened] #opening {
  display: none;
}
#opening > i {
  position: absolute;
}
#opening > .cover,
#opening > .ink {
  inset: 0;
  background: var(--window);
}
/* Under the window: it shows as the line of the ring, around where the window over it opens. */
#opening > .ink {
  background: var(--ink);
}
#opening > .ring,
#opening > .ball {
  border-radius: 50%;
}
#opening > .ring {${at(ring.x, ring.y, ring.r + ring.stroke / 2)}
  border: calc(var(--unit) * ${ring.stroke}) solid var(--ink);
}
${each.join('')}
@media (prefers-reduced-motion: no-preference) {
  #opening > .ball {
    animation: opening-beat ${BEAT}ms ease-in-out infinite;
  }
}
@keyframes opening-beat {
  18% {
    transform: scale(1.14);
  }
  36%,
  100% {
    transform: scale(1);
  }
}
`
}

export const opening: Plugin = {
  name: 'opening',
  resolveId: (id) => (id === STYLE ? `\0${STYLE}` : undefined),
  load: (id) => (id === `\0${STYLE}` ? style() : undefined),
  transformIndexHtml(html) {
    if (!html.includes('<!-- opening -->')) return html
    return html.replace('<!-- opening -->', markup())
  },
}
