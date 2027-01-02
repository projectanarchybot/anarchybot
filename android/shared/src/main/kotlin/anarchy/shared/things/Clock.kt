// A time zone as people call the clock, without saying it is one: "Brasília"
// (web/src/settings/general/zone.ts).
package anarchy.shared.things

private val BEFORE = Regex("^Horário (Padrão )?(de |do |da )?")
private val AFTER = Regex(" (Standard )?Time$")

/** `said` is the long name the system gives the zone, in the language of the app. */
fun clockName(said: String): String = said.replace(BEFORE, "").replace(AFTER, "")
