/** The skills of the approved drawing, and what asking about them does in the demo. */
import { Refusal, type FoundSkill, type Skill, type SkillDraft, type SkillFinding, type SkillProposal, type SkillQuestion, type SkillVerdict, type SkillVersion, type Skills } from '../protocol'
import { at, DAY, yesterday } from './data'
import { replaced, without } from './settings'

type Kept = Skill & { past: SkillVersion[] }

const STEPS = 'Rode os testes de Pix e de cartão.'
const PAYMENT = 'Roda os testes de Pix e cartão e diz o que quebrou.'

const skill = (id: string, name: string, about: string, more: Partial<Kept>): Kept => ({
  id,
  name,
  about,
  icon: 'sparkle',
  color: 'blue',
  version: 1,
  uses: 0,
  agentIds: [],
  text: about,
  at: yesterday(17),
  past: [],
  ...more,
})

const before = (version: number, days: number, agentId?: string): SkillVersion => ({
  version,
  name: 'Testar pagamento',
  about: PAYMENT,
  text: STEPS,
  agentId,
  at: Date.now() - days * DAY,
})


const demoSkills = (): Kept[] => [
  skill('pagamento', 'Testar pagamento', PAYMENT, {
    icon: 'flask',
    color: 'green',
    version: 4,
    uses: 23,
    agentIds: ['ivo', 'nina'],
    text: `${STEPS}\nPare no primeiro erro.`,
    at: at(0, 1),
    past: [before(3, 10, 'ivo'), before(2, 18)],
  }),
  skill('publicar', 'Publicar versão', 'Confere, muda o número e escreve as notas.', { icon: 'rocket', color: 'orange', version: 2, agentIds: ['tobias'] }),
  skill('tela', 'Tela nova', 'Desenha no padrão do projeto, claro e escuro.', { icon: 'palette', color: 'violet', version: 7, agentIds: ['dora'] }),
  skill('documentar', 'Escrever documentação', 'Frases curtas, com um exemplo que funciona.', { icon: 'book', agentIds: ['ivo', 'dora', 'tobias'] }),
]

const demoProposals: SkillProposal[] = [
  {
    id: 'casos',
    agentId: 'ivo',
    at: at(14, 40),
    skillId: 'pagamento',
    name: 'Testar pagamento',
    about: PAYMENT,
    text: `${STEPS}\nRode todos, mesmo com erro, e junte os resultados.\nTeste também com o valor do pedido alterado.`,
    reason: 'Esqueceu este caso duas vezes',
  },
]

/** What a look over the skills found, in the scene of the tidying. */
const demoFindings: SkillFinding[] = [
  { id: 'orfa', kind: 'orphan', skillId: 'publicar' },
  { id: 'parecidas', kind: 'similar', skillId: 'tela', otherId: 'documentar' },
]

/** What a folder of the computer of the server has, whichever is asked for. */
const found: FoundSkill[] = [
  { folder: 'revisar-pr', name: 'Revisar mudança', about: 'Lê o diff e aponta o que pode quebrar.', text: 'Leia o diff inteiro antes.', ignored: 2 },
  { folder: 'quebrada', name: '', about: '', text: '', ignored: 0, problem: 'incomplete' },
]

export class DemoSkills {
  #skills: Kept[]
  #proposals: SkillProposal[]
  #findings: SkillFinding[]

  constructor(empty: boolean, untidy: boolean) {
    this.#findings = untidy ? demoFindings : []
    this.#skills = empty ? [] : demoSkills()
    this.#proposals = empty ? [] : demoProposals
  }

  get waiting(): number {
    return this.#proposals.length
  }

  /** The skills an agent knows. */
  of(agentId: string): string[] {
    return this.#skills.filter((one) => one.agentIds.includes(agentId)).map((one) => one.id)
  }

  equip(agentId: string, chosen: string[]): void {
    this.#skills = this.#skills.map((one) => {
      const others = one.agentIds.filter((id) => id !== agentId)
      return { ...one, agentIds: chosen.includes(one.id) ? [...others, agentId] : others }
    })
  }

  answer(question: SkillQuestion): unknown {
    switch (question.type) {
      case 'skills':
        return this.#overview()
      case 'skill':
        return this.#skill(question.id)
      case 'putSkill':
        return this.#write(question.skill, question.answers)
      case 'removeSkill':
        this.#skills = without(this.#skills, question.id)
        this.#proposals = this.#proposals.filter((one) => one.skillId !== question.id)
        return
      case 'skillVersions':
        return this.#kept(question.id).past
      case 'restoreSkillVersion': {
        const now = this.#kept(question.id)
        const old = now.past.find((one) => one.version === question.version)
        if (!old) throw new Refusal('missing')
        const { name, about, text } = old
        return this.#write({ ...now, name, about, text })
      }
      case 'refuseSkillProposal':
        this.#proposals = without(this.#proposals, question.id)
        return
      case 'skillFindings':
        return this.#findings
      case 'joinSkills': {
        const [first, second] = this.#pair(question.id)
        return { name: first.name, about: first.about, text: `${first.text}\n${second.text}`, version: first.version }
      }
      case 'answerSkillFinding':
        return this.#settle(question.id, question.answer)
      case 'skillFolder':
        return found
    }
  }

  #pair(id: string): [Kept, Kept] {
    const finding = this.#findings.find((one) => one.id === id)
    if (!finding?.otherId) throw new Refusal('missing')
    return [this.#kept(finding.skillId), this.#kept(finding.otherId)]
  }

  #settle(id: string, answer: SkillVerdict): void {
    const finding = this.#findings.find((one) => one.id === id)
    if (!finding) throw new Refusal('missing')
    if (answer.verdict === 'remove') this.#skills = without(this.#skills, finding.skillId)
    if (answer.verdict === 'join') {
      const [first, second] = this.#pair(id)
      const agentIds = [...new Set([...first.agentIds, ...second.agentIds])]
      this.#skills = without(this.#skills, second.id)
      this.#write({ ...first, ...answer, agentIds })
    }
    this.#findings = without(this.#findings, id)
  }

  #overview(): Skills {
    return {
      skills: this.#skills
        .map(({ id, name, about, icon, color, version, uses, agentIds }) => ({ id, name, about, icon, color, version, uses, agentIds }))
        .sort((a, b) => a.name.localeCompare(b.name)),
      proposals: this.#proposals,
    }
  }

  #kept(id: string): Kept {
    const kept = this.#skills.find((one) => one.id === id)
    if (!kept) throw new Refusal('missing')
    return kept
  }

  #skill(id: string): Skill {
    const { past: _, ...kept } = this.#kept(id)
    return kept
  }

  #write(draft: SkillDraft, answers?: string): Skill {
    const known = this.#skills.find((one) => one.id === draft.id)
    if ((known?.version ?? 0) !== draft.version) throw new Refusal(known ? 'changed' : 'missing')
    const name = draft.name.trim()
    if (this.#skills.some((one) => one.id !== draft.id && one.name.toLowerCase() === name.toLowerCase())) throw new Refusal('taken')
    const proposal = this.#proposals.find((one) => one.id === answers)
    const author = proposal && proposal.text === draft.text ? proposal.agentId : undefined
    const same = known && known.name === name && known.about === draft.about && known.text === draft.text
    let past = known?.past ?? []
    if (known && !same) {
      const { name: was, about, text, agentId, at: when } = known
      past = [{ version: known.version, name: was, about, text, agentId, at: when }, ...past]
    }
    const version = draft.version + (same ? 0 : 1)
    this.#skills = replaced(this.#skills, { uses: 0, ...known, ...draft, name, version, past, agentId: author, at: Date.now() })
    this.#proposals = this.#proposals.filter((one) => one.id !== answers)
    return this.#skill(draft.id)
  }
}
