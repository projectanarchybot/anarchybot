import { Lexer } from 'marked'
import { describe, expect, it } from 'vitest'
import { decodeEntities, MarkdownStream } from './markdown'
import { parse } from './markdown-blocks'

// The words of a well known reader, as `ui/Markdown.svelte` drew them when it was the one in use.
type Any = { type: string; raw?: string; text?: string; tokens?: Any[]; href?: string; depth?: number; start?: unknown } & Record<string, unknown>

const spaced = (text: string): string => decodeEntities(text).replace(/\s+/g, ' ')

const inside = (tokens: Any[] = []): string => tokens.map(inlineDrawn).join('')

function inlineDrawn(token: Any): string {
  switch (token.type) {
    case 'text':
      return token.tokens ? inside(token.tokens) : spaced(token.text ?? '')
    case 'escape':
      return token.text ?? ''
    case 'codespan':
      return `<code>${token.text}</code>`
    case 'br':
      return '<br>'
    case 'link':
      return `<a ${token.href}>${inside(token.tokens)}</a>`
    case 'image':
      return `<img ${token.href}>${token.text}</img>`
    case 'strong':
    case 'em':
    case 'del':
      return `<${token.type}>${inside(token.tokens)}</${token.type}>`
    default:
      return token.raw ?? ''
  }
}

function blockDrawn(token: Any): string {
  type Cells = { align?: string | null; tokens: Any[] }[]
  const row = (cells: Cells) => cells.map((cell) => `|${cell.align ?? ''}:${inside(cell.tokens).trim()}`).join('')
  switch (token.type) {
    case 'space':
    case 'def':
    case 'checkbox':
      return ''
    case 'heading':
      return `<h${token.depth}>${inside(token.tokens).trim()}`
    case 'paragraph':
      return `<p>${inside(token.tokens).trim()}</p>`
    case 'code':
      return `<pre>${token.text}</pre>`
    case 'hr':
      return '<hr>'
    case 'blockquote':
      return `<quote>${(token.tokens ?? []).map(blockDrawn).join('')}</quote>`
    case 'list': {
      const items = token.items as { task: boolean; checked?: boolean; tokens: Any[] }[]
      const drawn = items.map((item) => `<li${item.task ? ` ${item.checked}` : ''}>${item.tokens.map(blockDrawn).join('').trim()}`)
      return `<list ${typeof token.start === 'number' ? token.start : ''}>${drawn.join('')}</list>`
    }
    case 'table':
      return `<table>${[token.header as Cells, ...(token.rows as Cells[])].map(row).join('\n')}</table>`
    default:
      return token.tokens ? inside(token.tokens).trim() : (token.raw ?? '')
  }
}

const drawn = (tokens: unknown): string => (tokens as Any[]).map(blockDrawn).join('\n').replace(/\n+/g, '\n').trim()

const CASES = [
  'Uma linha.\nOutra linha.\n\nOutro parágrafo.',
  '# Um\n## Dois ##\n###### Seis\n#não é título\n####### sete',
  'Título antigo\n===\n\nOutro\n---\n\n---\n\n***\n',
  '- um\n- dois\n  - dentro\n    - mais dentro\n- três',
  '* um\n* dois\n\n+ outra lista\n+ dois',
  '1. um\n2. dois\n   - dentro\n3. três',
  '3. três\n4. quatro',
  '1) um\n2) dois',
  '1. **Passo**: faça isto\n\n   ```bash\n   npm test\n\n   npm run build\n   ```\n\n2. Depois isto',
  '- um\n\n- dois\n\n- três',
  '- um\n\n  continua\n- dois',
  '- um\ncontinua\n- dois',
  'Leve:\n- pão\n- leite\n\nObrigado.',
  'Foi em\n1986. Um ano bom.',
  '- [ ] a fazer\n- [x] feito\n- [X] feito também\n- normal',
  '-\n- vazio acima',
  '```rust\nlet a = 1;\n\nlet b = `x`;\n```\nDepois.',
  '~~~\n```\n~~~',
  '```\nsem fim\n\nainda dentro',
  '````md\n```js\n1\n```\n````',
  '    código com recuo\n    mais\n\nfim',
  '> uma citação\n> em duas linhas\n>\n> - lista\n> - dentro\n\nfora',
  '> continua\nsem o sinal',
  '> > dentro de outra',
  '| A | B |\n|---|---|\n| 1 | 2 |\n| 3 | 4 |\n\nfim',
  'A | B\n:-- | --:\n1 | **2**',
  '| A | B | C |\n|:-:|---|---|\n| `x` | falta |\n| um \\| dois | 2 | 3 | sobra |',
  'Texto antes\n| A | B |\n|---|---|\n| 1 | 2 |',
  '**negrito** *itálico* ***os dois*** __negrito__ _itálico_ ~~riscado~~',
  '**negrito com *itálico* dentro** e *itálico com **negrito** dentro*',
  'nome_do_arquivo_novo e 2 * 3 * 4 e a*b e __init__ e **sem fim',
  '**"entre aspas"** e **R$ 30**, **50%**. (**assim**)',
  '`código` e ``com ` dentro`` e ` espaço ` e `sem fim',
  '`**não é negrito**` e **`é código`**',
  '[link](https://exemplo.com) e [com título](https://exemplo.com "Título") e [**negrito**](https://exemplo.com/a_b_c)',
  '[parênteses](https://exemplo.com/a_(b)) e [vazio]() e [sem link] e [x] e [a](b c)',
  '![foto](https://exemplo.com/a.png) e ![](https://exemplo.com/b.png)',
  'Veja [a página][1], [outra][] e [atalho].\n\n[1]: https://exemplo.com/1\n[outra]: https://exemplo.com/2 "Título"\n[Atalho]: <https://exemplo.com/3>',
  'Em https://exemplo.com/a?b=1&c=2, ou (https://exemplo.com/x). E www.exemplo.com!',
  'Escreva para maria@exemplo.com ou <joao@exemplo.com>, ou veja <https://exemplo.com/y>.',
  '**https://exemplo.com** e https://exemplo.com/a_b_c',
  '\\*sem ênfase\\* e \\_nem aqui\\_ e C:\\pasta e 1\\. um',
  'a &amp; b &lt;c&gt; e AT&T e &copy; e <b>marca</b> e <a href="x_y_z">w</a> e 3 < 4 > 2',
  'linha com dois espaços  \nquebra e barra\\\noutra',
  'Emoji 🎉**negrito**🎉 e **🎉 festa**',
  '# Título com `código` e [link](https://exemplo.com)\n\n1. Um:\n   - a\n   - b\n\n2. Dois\n\n---\n\nFim.',
]

describe('parse', () => {
  it.each(CASES)('reads as the well known one: %j', (text) => {
    expect(drawn(parse(text))).toBe(drawn(new Lexer({ gfm: true, breaks: true }).lex(text)))
  })

  it('reads the pages of the memory only when asked', () => {
    expect(JSON.stringify(parse('Veja [[Casa ]].', true))).toContain('{"type":"wiki","title":"Casa"}')
    expect(drawn(parse('Veja [[Casa]].'))).toBe('<p>Veja [[Casa]].</p>')
    expect(drawn(parse('`[[Casa]]`', true))).toBe('<p><code>[[Casa]]</code></p>')
  })
})

/** The same numbers at each run, so that what fails can be seen again. */
function* chance(seed: number): Generator<number> {
  for (let state = seed; ; ) {
    state = (state * 1_103_515_245 + 12_345) % 2_147_483_648
    yield state / 2_147_483_648
  }
}

const PARTS = [...'*_~`[]()!<>|#-+=:\\&@"\'\n\n\n  ', '**', '```', '- ', '1. ', '> ', '\n\n', '|-|-|\n', 'a', 'palavra', 'https://x.com', '[a](b)', '    ', '\t', 'ç', '🎉']

function anything(seed: number): string {
  const numbers = chance(seed)
  return Array.from({ length: 60 }, () => PARTS[Math.floor(numbers.next().value! * PARTS.length)]).join('')
}

describe('anything written', () => {
  it('is all in some block, and is the same in pieces', () => {
    for (let seed = 1; seed <= 2000; seed++) {
      const text = anything(seed)
      const blocks = parse(text)
      expect(blocks.map((block) => block.raw).join(''), text).toBe(text)

      const stream = new MarkdownStream()
      for (const letter of text) stream.push(letter)
      stream.close()
      expect(drawn(stream.settled), text).toBe(drawn(blocks))
    }
  })

  // Written by somebody who wants the page to stop.
  it.each(['[', '![', '[a](', '*a ', '_a_ *', '`a``', '> ', '- ', '<', '@a', 'a@', '~~a ', '|', '(', '\\', '#', '**a*', '[[', 'https://', '1. ', ' '])(
    'takes no time in %j over and over',
    (piece) => {
      const text = piece.repeat(20_000)
      const start = performance.now()
      parse(text, true)
      parse(`a ${text} b`)
      expect(performance.now() - start).toBeLessThan(1000)
    },
  )
})

describe('formulas and drawn blocks', () => {
  it('takes a formula of its own, closed or still being written', () => {
    expect(parse('antes\n$$\nx^2\n$$\ndepois').map((block) => block.type)).toEqual(['paragraph', 'formula', 'paragraph'])
    expect(parse('$$\nx^2')).toMatchObject([{ type: 'formula', open: true }])
  })

  it('takes one in the line, and leaves money alone', () => {
    expect(JSON.stringify(parse('a área é \\(\\pi r^2\\).'))).toContain('"type":"formula"')
    expect(JSON.stringify(parse('de R$ 10 a R$ 20'))).not.toContain('formula')
  })

  it('says the language of a block and whether it was closed', () => {
    expect(parse('```Mermaid title\nA\n```')).toMatchObject([{ type: 'code', lang: 'mermaid' }])
    expect(parse('```mermaid\nA')).toMatchObject([{ type: 'code', open: true }])
  })
})
