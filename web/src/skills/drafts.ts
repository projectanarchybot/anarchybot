/** What a skill is while it is written, and how far it can go. The server has the same ceilings. */
import flask from 'lucide-static/icons/flask-conical.svg?raw'
import palette from 'lucide-static/icons/palette.svg?raw'
import rocket from 'lucide-static/icons/rocket.svg?raw'
import type { AgentColor, Skill, SkillDraft, SkillIcon, SkillProposal } from '../lib/protocol'
import type { IconSource } from '../ui/icons'

export const MOST_SKILLS = 100
export const LONGEST_NAME = 60
export const LONGEST_ABOUT = 160
/** In bytes, since the text is what an agent reads whole. */
export const LONGEST_TEXT = 32_000

export const tooLong = (text: string): boolean => new TextEncoder().encode(text).length > LONGEST_TEXT

export const SKILL_ICONS: Record<SkillIcon, IconSource> = {
  flask: { svg: flask },
  rocket: { svg: rocket },
  palette: { svg: palette },
  book: 'bookOpen',
  sparkle: 'sparkle',
  terminal: 'squareTerminal',
  globe: 'globe',
  shield: 'shield',
}

export const fieldsOf = ({ id, name, about, text, icon, color, version, agentIds }: Skill): SkillDraft => ({
  id,
  name,
  about,
  text,
  icon,
  color,
  version,
  agentIds,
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
})

/** A skill as it would be with what was suggested. A new one looks like who suggested it, which is who uses it at first. */
export function draftOf(proposal: SkillProposal, skill: Skill | undefined, color: AgentColor, newId: string): SkillDraft {
  const { name, about, text } = proposal
  const base = skill ? fieldsOf(skill) : { ...emptyDraft(newId, color), agentIds: [proposal.agentId] }
  return { ...base, name, about, text }
}
