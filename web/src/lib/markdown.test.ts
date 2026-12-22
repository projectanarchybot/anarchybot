import { Lexer } from 'marked'
import { describe, expect, it } from 'vitest'
import { decodeEntities, MarkdownStream, safeHref } from './markdown'

const ANSWER = `Achei a causa. São **duas** coisas:

1. O botão cria um identificador novo.
2. O servidor não procura o antigo.

   Isso vale também para o boleto.

- item solto
- outro

## O que mudou

| Arquivo | Linhas |
|---|---|
| \`checkout.rs\` | 5 |

\`\`\`rust
let id = pedido.chave_unica();

if let Some(feita) = buscar(&id).await? {
\`\`\`

> Uma citação
> em duas linhas

Título antigo
---

Fim, com \`código\` e [link](https://example.com).
`

const shape = (tokens: { type: string; raw: string }[]) =>
  tokens.filter((token) => token.type !== 'space').map((token) => [token.type, token.raw.trimEnd()])

const whole = (text: string) => shape(new Lexer({ gfm: true, breaks: true }).lex(text))

describe('MarkdownStream', () => {
  it.each([1, 2, 3, 7, 40, 5000])('ends equal to parsing the whole answer, in pieces of %i', (size) => {
    const stream = new MarkdownStream()
    for (let at = 0; at < ANSWER.length; at += size) stream.push(ANSWER.slice(at, at + size))
    stream.close()

    expect(stream.text).toBe(ANSWER)
    expect(shape(stream.settled)).toEqual(whole(ANSWER))
  })

  it('never changes a block it already settled', () => {
    const stream = new MarkdownStream()
    let before: unknown[] = []
    for (const letter of ANSWER) {
      stream.push(letter)
      expect(stream.settled.slice(0, before.length)).toEqual(before)
      before = stream.settled
    }
  })

  it('keeps the part it parses again small', () => {
    const stream = new MarkdownStream()
    for (let i = 0; i < 500; i++) stream.push(`Parágrafo ${i}.\n\n`)

    expect(stream.tail.length).toBeLessThanOrEqual(2)
    expect(stream.settled.length).toBeGreaterThan(900)
  })

  it('resolves a link defined at the end', () => {
    const stream = new MarkdownStream()
    stream.push('Veja [a página][1].\n\n')
    stream.push('[1]: https://example.com\n')
    stream.close()

    expect(JSON.stringify(stream.settled)).toContain('"type":"link"')
  })
})

describe('safeHref', () => {
  it('accepts pages and e-mail', () => {
    expect(safeHref('https://example.com/a')).toBe('https://example.com/a')
    expect(safeHref('mailto:a@example.com')).toBe('mailto:a@example.com')
  })

  it.each(['javascript:alert(1)', ' JaVaScRiPt:alert(1)', 'data:text/html,x', 'file:///etc/passwd', '/relative'])(
    'refuses %s',
    (href) => expect(safeHref(href)).toBeUndefined(),
  )
})

describe('decodeEntities', () => {
  it('reads the common ones and leaves the rest as written', () => {
    expect(decodeEntities('a &amp; b &lt;i&gt; &#39;x&#39; &#x2212;1')).toBe("a & b <i> 'x' −1")
    expect(decodeEntities('&unknown; &#99999999; &amp')).toBe('&unknown; &#99999999; &amp')
  })
})
