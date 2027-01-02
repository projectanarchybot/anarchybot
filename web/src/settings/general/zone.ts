/** A time zone as people call the clock, without saying it is one: "Brasília". */
export function placeOfZone(language: string, zone: string | undefined, at: number): string {
  const named = zone ?? Intl.DateTimeFormat().resolvedOptions().timeZone
  const parts = new Intl.DateTimeFormat(language, { timeZone: named, timeZoneName: 'longGeneric' }).formatToParts(at)
  const said = parts.find((part) => part.type === 'timeZoneName')?.value ?? named
  return said.replace(/^Horário (Padrão )?(de |do |da )?/, '').replace(/ (Standard )?Time$/, '')
}
