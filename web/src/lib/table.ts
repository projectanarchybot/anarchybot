/** A file of comparison as the markdown of a table. Every cell is written by the server between quotes. */
export function tableOf(csv: string): string {
  const rows: string[][] = [[]]
  for (const [, cell, end] of csv.matchAll(/"((?:[^"]|"")*)"(,|\n|$)/g)) {
    rows.at(-1)!.push(cell!.replaceAll('""', '"'))
    if (end === '\n') rows.push([])
  }
  const [head = [], ...body] = rows.filter((row) => row.length > 0)
  return [head, head.map(() => '---'), ...body].map((row) => `| ${row.map(plain).join(' | ')} |`).join('\n')
}

/** What a cell says, and nothing of it taken for markdown. An address stays one, to be a link. */
const plain = (cell: string): string => cell.replace(/^https?:\/\/\S+$/.test(cell) ? /\|/g : /[\\`*_[\]<>|~]/g, '\\$&')
