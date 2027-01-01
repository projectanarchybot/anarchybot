/** Hands the person a file made here. */
export function download(name: string, file: Blob): void {
  const url = URL.createObjectURL(file)
  downloadFrom(name, url)
  URL.revokeObjectURL(url)
}

/** Has the browser keep what an address of ours gives. */
export function downloadFrom(name: string, url: string): void {
  const link = document.createElement('a')
  link.href = url
  link.download = name
  link.click()
}

/** A name keeps only what every system takes in one. */
export function downloadJson(name: string, fallback: string, text: string): void {
  download(`${name.replace(/[^\p{L}\p{N} _-]/gu, '').trim() || fallback}.bot.json`, new Blob([text], { type: 'application/json' }))
}

/** With the mark that tells a sheet program the letters are UTF-8. */
export function downloadSheet(name: string, text: string): void {
  download(`${name}.csv`, new Blob([`\ufeff${text}`], { type: 'text/csv;charset=utf-8' }))
}
