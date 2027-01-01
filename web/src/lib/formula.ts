// The small language answers write formulas in, as the tree of MathML the browser already draws.
// What it cannot read stays as written.

export type Formula =
  | { tag: 'mi' | 'mn' | 'mo' | 'mtext'; text: string; upright?: true }
  | { tag: 'mspace'; width: string }
  | { tag: 'mrow' | 'mfrac' | 'msqrt' | 'mroot' | 'msup' | 'msub' | 'msubsup' | 'mover' | 'munder' | 'munderover'; children: Formula[] }

/** Deeper than any formula a person reads. */
const DEEPEST = 24
/** Longer than any formula worth drawing. */
const LONGEST = 2000

const LETTERS = new Map<string, string>(
  Object.entries({
    alpha: 'α', beta: 'β', gamma: 'γ', delta: 'δ', epsilon: 'ε', varepsilon: 'ε', zeta: 'ζ', eta: 'η', theta: 'θ', iota: 'ι', kappa: 'κ', lambda: 'λ',
    mu: 'μ', nu: 'ν', xi: 'ξ', pi: 'π', rho: 'ρ', sigma: 'σ', tau: 'τ', upsilon: 'υ', phi: 'φ', varphi: 'φ', chi: 'χ', psi: 'ψ', omega: 'ω',
    Gamma: 'Γ', Delta: 'Δ', Theta: 'Θ', Lambda: 'Λ', Xi: 'Ξ', Pi: 'Π', Sigma: 'Σ', Phi: 'Φ', Psi: 'Ψ', Omega: 'Ω',
  }),
)

const SIGNS = new Map<string, string>(
  Object.entries({
    times: '×', cdot: '⋅', div: '÷', pm: '±', mp: '∓', le: '≤', leq: '≤', ge: '≥', geq: '≥', ne: '≠', neq: '≠', approx: '≈', equiv: '≡',
    to: '→', rightarrow: '→', Rightarrow: '⇒', leftarrow: '←', leftrightarrow: '↔', infty: '∞', partial: '∂', nabla: '∇', in: '∈',
    notin: '∉', subset: '⊂', subseteq: '⊆', cup: '∪', cap: '∩', forall: '∀', exists: '∃', ldots: '…', dots: '…', cdots: '⋯',
    sum: '∑', prod: '∏', int: '∫', degree: '°', circ: '∘', propto: '∝', therefore: '∴', mid: '∣', lbrace: '{', rbrace: '}',
  }),
)
/** Those that carry what is under and over them. */
const BIG = new Set(['∑', '∏'])
const NAMES = new Set(['sin', 'cos', 'tan', 'log', 'ln', 'exp', 'max', 'min', 'lim', 'mod', 'det', 'gcd'])
const SPACES: Record<string, string> = { ',': '0.17em', ';': '0.28em', ':': '0.22em', quad: '1em', qquad: '2em', ' ': '0.25em' }
const ACCENTS: Record<string, string> = { hat: '^', bar: '‾', vec: '→', overline: '‾', tilde: '~', dot: '˙' }
const ESCAPED = new Set(['{', '}', '%', '$', '#', '&', '_'])

const row = (children: Formula[]): Formula => (children.length === 1 ? children[0]! : { tag: 'mrow', children })

export function readFormula(source: string): Formula | undefined {
  if (source.length > LONGEST) return undefined
  const tokens = source.match(/\\[a-zA-Z]+|\\[^a-zA-Z]|\d+(?:[.,]\d+)*|\s+|[\s\S]/gu) ?? []
  let at = 0

  const skip = () => {
    while (tokens[at] !== undefined && /^\s+$/.test(tokens[at]!)) at++
  }

  /** The words of `\text{…}`, spaces and all. */
  function words(): string | undefined {
    skip()
    if (tokens[at++] !== '{') return undefined
    let said = ''
    for (let depth = 0; at < tokens.length; at++) {
      const token = tokens[at]!
      if (token === '{') depth++
      else if (token === '}' && depth-- === 0) return at++, said
      else said += token.startsWith('\\') ? token.slice(1) : token
    }
    return undefined
  }

  /** What a command or a mark takes: a group between braces, or the next thing alone. */
  function argument(depth: number): Formula | undefined {
    skip()
    return tokens[at] === '{' ? group(depth) : atom(depth)
  }

  function group(depth: number): Formula | undefined {
    at++
    const inside = sequence('}', depth + 1)
    if (!inside || tokens[at++] !== '}') return undefined
    return { tag: 'mrow', children: inside }
  }

  function command(name: string, depth: number): Formula | undefined {
    if (name === 'frac' || name === 'dfrac' || name === 'tfrac') {
      const [top, bottom] = [argument(depth), argument(depth)]
      return top && bottom ? { tag: 'mfrac', children: [top, bottom] } : undefined
    }
    if (name === 'sqrt') {
      skip()
      let index: Formula | undefined
      if (tokens[at] === '[') {
        at++
        const inside = sequence(']', depth + 1)
        if (!inside || tokens[at++] !== ']') return undefined
        index = row(inside)
      }
      const inside = argument(depth)
      if (!inside) return undefined
      return index ? { tag: 'mroot', children: [inside, index] } : { tag: 'msqrt', children: [inside] }
    }
    if (name === 'text' || name === 'mathrm' || name === 'textbf' || name === 'operatorname') {
      const said = words()
      return said === undefined ? undefined : { tag: name === 'operatorname' || name === 'mathrm' ? 'mi' : 'mtext', text: said, upright: true }
    }
    if (name in ACCENTS) {
      const inside = argument(depth)
      return inside && { tag: 'mover', children: [inside, { tag: 'mo', text: ACCENTS[name]! }] }
    }
    // The size of a bracket is for the browser to choose.
    if (name === 'left' || name === 'right') {
      skip()
      if (tokens[at] === '.') at++
      return { tag: 'mrow', children: [] }
    }
    if (name in SPACES) return { tag: 'mspace', width: SPACES[name]! }
    if (name === '\\') return undefined
    if (ESCAPED.has(name)) return { tag: 'mo', text: name }
    const letter = LETTERS.get(name)
    if (letter) return { tag: 'mi', text: letter }
    if (NAMES.has(name)) return { tag: 'mi', text: name, upright: true }
    const sign = SIGNS.get(name)
    return sign ? { tag: 'mo', text: sign } : undefined
  }

  function atom(depth: number): Formula | undefined {
    skip()
    const token = tokens[at]
    if (token === undefined || depth > DEEPEST) return undefined
    if (token === '{') return group(depth)
    at++
    if (token.startsWith('\\')) return command(token.slice(1), depth)
    if (/^\d/.test(token)) return { tag: 'mn', text: token }
    if (/^\p{L}$/u.test(token)) return { tag: 'mi', text: token }
    if (token === '}' || token === '^' || token === '_') return undefined
    return { tag: 'mo', text: token === '-' ? '−' : token === "'" ? '′' : token }
  }

  /** Puts over and under a thing what `^` and `_` give it. */
  function scripted(base: Formula, depth: number): Formula | undefined {
    let under: Formula | undefined
    let over: Formula | undefined
    for (skip(); tokens[at] === '^' || tokens[at] === '_'; skip()) {
      const up = tokens[at++] === '^'
      const held = argument(depth)
      if (!held || (up ? over : under)) return undefined
      if (up) over = held
      else under = held
    }
    if (!under && !over) return base
    const big = (base.tag === 'mo' && BIG.has(base.text)) || (base.tag === 'mi' && base.text === 'lim')
    if (under && over) return { tag: big ? 'munderover' : 'msubsup', children: [base, under, over] }
    if (under) return { tag: big ? 'munder' : 'msub', children: [base, under] }
    return { tag: big ? 'mover' : 'msup', children: [base, over!] }
  }

  function sequence(until: string | undefined, depth: number): Formula[] | undefined {
    const all: Formula[] = []
    for (skip(); at < tokens.length && tokens[at] !== until; skip()) {
      const base = atom(depth)
      const whole = base && scripted(base, depth)
      if (!whole) return undefined
      all.push(whole)
    }
    return all
  }

  const all = sequence(undefined, 0)
  return all && all.length > 0 ? row(all) : undefined
}
