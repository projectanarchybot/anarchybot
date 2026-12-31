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
