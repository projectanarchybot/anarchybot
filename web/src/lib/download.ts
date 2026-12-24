/** Hands the person a JSON file, made here. A name keeps only what every system takes in one. */
export function downloadJson(name: string, fallback: string, text: string): void {
  const link = document.createElement('a')
  link.href = URL.createObjectURL(new Blob([text], { type: 'application/json' }))
  link.download = `${name.replace(/[^\p{L}\p{N} _-]/gu, '').trim() || fallback}.bot.json`
  link.click()
  URL.revokeObjectURL(link.href)
}
