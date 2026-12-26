/** Hands the person a file made here. A name keeps only what every system takes in one. */
function handOver(name: string, fallback: string, ending: string, type: string, text: string): void {
  const link = document.createElement('a')
  link.href = URL.createObjectURL(new Blob([text], { type }))
  link.download = `${name.replace(/[^\p{L}\p{N} _-]/gu, '').trim() || fallback}${ending}`
  link.click()
  URL.revokeObjectURL(link.href)
}

export function downloadJson(name: string, fallback: string, text: string): void {
  handOver(name, fallback, '.bot.json', 'application/json', text)
}

/** With the mark that tells a sheet program the letters are UTF-8. */
export function downloadSheet(name: string, text: string): void {
  handOver('', name, '.csv', 'text/csv;charset=utf-8', `\ufeff${text}`)
}
