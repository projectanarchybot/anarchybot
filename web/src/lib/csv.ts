/** The rows of a file of values split by `separator`, with quotes around the ones that need them. */
export function csvRows(text: string, separator = ','): string[][] {
  const all: string[][] = []
  let row: string[] = []
  let cell = ''
  let quoted = false
  for (let at = 0; at < text.length; at++) {
    const one = text.charAt(at)
    if (quoted) {
      if (one !== '"') cell += one
      else if (text[at + 1] === '"') cell += text[at++]
      else quoted = false
    } else if (one === '"') quoted = true
    else if (one === separator) {
      row.push(cell)
      cell = ''
    } else if (one === '\n') {
      all.push([...row, cell])
      row = []
      cell = ''
    } else if (one !== '\r') cell += one
  }
  if (cell || row.length > 0) all.push([...row, cell])
  return all
}
