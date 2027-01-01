/** Hands the person a file made here. */
export function download(name: string, file: Blob): void {
  const link = document.createElement('a')
  link.href = URL.createObjectURL(file)
  link.download = name
  link.click()
  URL.revokeObjectURL(link.href)
}

/** A name keeps only what every system takes in one. */
export function downloadJson(name: string, fallback: string, text: string): void {
  download(`${name.replace(/[^\p{L}\p{N} _-]/gu, '').trim() || fallback}.bot.json`, new Blob([text], { type: 'application/json' }))
}

/** With the mark that tells a sheet program the letters are UTF-8. */
export function downloadSheet(name: string, text: string): void {
  download(`${name}.csv`, new Blob([`\ufeff${text}`], { type: 'text/csv;charset=utf-8' }))
}
