/** What a skill is while it is written, and how far it can go. The server has the same ceilings. */
import type { AgentColor, Skill, SkillDraft, SkillIcon, SkillProposal } from '../lib/protocol'
import type { IconSource } from '../ui/icons'
import { more } from '../ui/moreIcons'

export const MOST_SKILLS = 100
export const LONGEST_NAME = 60
export const LONGEST_ABOUT = 160
/** In bytes, since the text is what an agent reads whole. */
export const LONGEST_TEXT = 32_000
export const MOST_FILES = 10
/** What the files of one skill may weigh together. */
export const MOST_FILE_BYTES = 10 * 1024 * 1024

/** A text to be written on is filled in a copy; everything else is only read. */
const FILLED = /\.(docx?|odt|rtf)$/i
const SHEETS = /\.(xlsx?|ods|csv|tsv)$/i

export const lookOfFile = (name: string): { tone: 'blue' | 'green'; fills: boolean } => ({
  tone: SHEETS.test(name) ? 'green' : 'blue',
  fills: FILLED.test(name),
})

export const tooLong = (text: string): boolean => new TextEncoder().encode(text).length > LONGEST_TEXT

export const SKILL_ICONS: Record<SkillIcon, IconSource> = {
  flask: more.flask,
  rocket: more.rocket,
  palette: more.palette,
  book: 'bookOpen',
  sparkle: 'sparkle',
  terminal: 'squareTerminal',
  globe: 'globe',
  shield: 'shield',
}

export const fieldsOf = ({ id, name, about, text, icon, color, version, agentIds, files }: Skill): SkillDraft => ({
  id,
  name,
  about,
  text,
  icon,
  color,
  version,
  agentIds,
  files: files.map((file) => file.id),
})

export const emptyDraft = (id: string, color: AgentColor): SkillDraft => ({
  id,
  name: '',
  about: '',
  text: '',
  icon: 'sparkle',
  color,
  version: 0,
  agentIds: [],
  files: [],
})

/** A skill as it would be with what was suggested. A new one looks like who suggested it, which is who uses it at first. */
export function draftOf(proposal: SkillProposal, skill: Skill | undefined, color: AgentColor, newId: string): SkillDraft {
  const { name, about, text } = proposal
  const base = skill ? fieldsOf(skill) : { ...emptyDraft(newId, color), agentIds: [proposal.agentId] }
  return { ...base, name, about, text }
}
