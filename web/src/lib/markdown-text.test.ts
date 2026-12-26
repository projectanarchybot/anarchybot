import { describe, expect, it } from 'vitest'
import { parse } from './markdown-blocks'
import { tableCsv, tableText } from './markdown-text'

const table = (cells: string) => {
  const [block] = parse(`| Nome | Valor |\n|---|---|\n${cells}`)
  if (block?.type !== 'table') throw new Error('not a table')
  return block
}

describe('a table taken to a sheet', () => {
  it.each(['=1+1', '+cmd', '-2+3', '@soma'])('never lets %s run as a formula', (cell) => {
    const { header, rows } = table(`| ${cell} | 1 |`)
    expect(tableText(header, rows)).toContain(`'${cell}`)
    expect(tableCsv(header, rows, ',')).toContain(`"'${cell}"`)
  })

  it.each(['-12,50', '-R$ 1.200,00', '+5%'])('leaves the number %s a number', (cell) => {
    const { header, rows } = table(`| a | ${cell} |`)
    expect(tableText(header, rows)).toBe(`Nome\tValor\na\t${cell}`)
  })

  it('doubles the quotes of a value', () => {
    const { header, rows } = table('| diz "oi"; e sai | 1 |')
    expect(tableCsv(header, rows, ';')).toBe('"Nome";"Valor"\r\n"diz ""oi""; e sai";"1"')
  })
})
