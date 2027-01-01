/** Which bot a note is for: the one it names, else the one of the board, else the first. */
export function taskBot<T extends { id: string; name: string }>(words: string, bots: T[], ofBoard?: string): T | undefined {
  const said = new Set(words.toLocaleLowerCase().split(/[^\p{L}\p{N}]+/u))
  return bots.find((bot) => said.has(bot.name.toLocaleLowerCase())) ?? bots.find((bot) => bot.id === ofBoard) ?? bots[0]
}
