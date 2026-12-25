/** What a file of an e-mail is, by how its name ends: that decides how it is drawn and opened. */
export function kindOf(name: string): 'image' | 'pdf' | 'words' | 'other' {
  if (/\.(png|jpe?g|gif|webp)$/i.test(name)) return 'image'
  if (/\.pdf$/i.test(name)) return 'pdf'
  return /\.(txt|md|csv|docx|xlsx)$/i.test(name) ? 'words' : 'other'
}
