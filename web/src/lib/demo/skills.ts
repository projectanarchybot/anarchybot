/** The skills of the approved drawing, and what asking about them does in the demo. */
import {
  Refusal,
  type FoundSkill,
  type Proved,
  type Skill,
  type SkillDraft,
  type SkillExample,
  type SkillFile,
  type SkillFinding,
  type SkillProposal,
  type SkillQuestion,
  type SkillVerdict,
  type SkillVersion,
  type Skills,
} from '../protocol'
import { newId } from '../route'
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
  files: [],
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

/** The skill with files and examples of the drawing, and the change suggested to it. */
const BUDGET = 'Preencha o modelo, confira os preços na tabela e mande para eu ver.'

const budgetSkill = (): Kept =>
  skill('orcamento', 'Orçamento para cliente', BUDGET, {
    color: 'violet',
    version: 2,
    uses: 6,
    agentIds: ['ivo'],
    files: [
      { id: 'modelo', name: 'Modelo de orçamento.docx', bytes: 24_000 },
      { id: 'precos', name: 'Preços de dezembro.xlsx', bytes: 11_000 },
    ],
  })

const budgetProposal: SkillProposal = {
  id: 'validade',
  agentId: 'ivo',
  at: at(10, 12),
  skillId: 'orcamento',
  name: 'Orçamento para cliente',
  about: BUDGET,
  text: `${BUDGET}\nSempre dizer até quando o preço vale.`,
  reason: 'Você corrigiu isto duas vezes',
}

const december = (day: number): number => new Date(new Date().getFullYear(), 11, day).getTime()

const budgetExamples = (): SkillExample[] => [
  { id: 'festa', title: 'Festa para 40 pessoas', request: 'Faça o orçamento da festa para 40 pessoas.', conversationId: 'pix', at: december(12) },
  { id: 'bolo', title: 'Só o bolo, para sábado', request: 'Só o bolo, para sábado.', conversationId: 'pix', at: december(3) },
]

const ORDER = 'Salgados, bolo e bebidas: R$ 1.480. Entrega no sábado, às 15:00.'

const proved: Proved[] = [
  { title: 'Festa para 40 pessoas', request: 'Faça o orçamento da festa para 40 pessoas.', before: ORDER, after: `${ORDER} Preço válido até 31 de dezembro.` },
  { title: 'Só o bolo, para sábado', request: 'Só o bolo, para sábado.', before: 'Bolo para 40 pessoas: R$ 260.', after: 'Bolo para 40 pessoas: R$ 260. Preço válido até 31 de dezembro.' },
]

/** What a look over the skills found, in the scene of the tidying. */
const demoFindings: SkillFinding[] = [
  { id: 'orfa', kind: 'orphan', skillId: 'publicar' },
  { id: 'parecidas', kind: 'similar', skillId: 'tela', otherId: 'documentar' },
]

/** What a folder of the computer of the server has, whichever is asked for. */
const found: FoundSkill[] = [
  { folder: 'revisar-pr', at: '/skills/revisar-pr', name: 'Revisar mudança', about: 'Lê o diff e aponta o que pode quebrar.', text: 'Leia o diff inteiro antes.', files: [], ignored: 2 },
  { folder: 'quebrada', at: '/skills/quebrada', name: '', about: '', text: '', files: [], ignored: 0, problem: 'incomplete' },
]

export class DemoSkills {
  #skills: Kept[]
  #proposals: SkillProposal[]
  #findings: SkillFinding[]
  #examples = new Map<string, SkillExample[]>()
  /** Every file sent here or of a skill, to say its name and size by its id. */
  #files = new Map<string, SkillFile>()

  constructor(empty: boolean, untidy: boolean, quoting: boolean) {
    this.#findings = untidy ? demoFindings : []
    this.#skills = empty ? [] : quoting ? [budgetSkill(), ...demoSkills()] : demoSkills()
    this.#proposals = empty ? [] : quoting ? [budgetProposal] : demoProposals
    if (quoting) this.#examples.set('orcamento', budgetExamples())
    for (const file of this.#skills.flatMap((one) => one.files)) this.#files.set(file.id, file)
  }

  keepFile(file: File): SkillFile {
    const kept = { id: newId(), name: file.name, bytes: file.size }
    this.#files.set(kept.id, kept)
    return kept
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
        const { files: _, ...rest } = now
        return this.#write({ ...rest, name, about, text })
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
      case 'skillFolderFiles':
        return []
      case 'skillExamples':
        return this.#examples.get(question.skillId) ?? []
      case 'keepExample': {
        const { id, skillId, asked, conversationId } = question
        const example = { id, title: asked.slice(0, 60), request: asked, conversationId, at: Date.now() }
        this.#examples.set(skillId, [...(this.#examples.get(skillId) ?? []), example])
        return
      }
      case 'removeExample':
        for (const [skillId, examples] of this.#examples) this.#examples.set(skillId, without(examples, question.id))
        return
      case 'proofCost': {
        const skillId = this.#proposals.find((one) => one.id === question.proposalId)?.skillId
        return { examples: skillId ? (this.#examples.get(skillId)?.length ?? 0) : 0, costUsd: 0.04 }
      }
      case 'proveSkill':
        return proved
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
      const files = [...first.files, ...second.files].map((file) => file.id)
      this.#skills = without(this.#skills, second.id)
      this.#write({ ...first, ...answer, agentIds, files })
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
    const { files: ids, ...written } = draft
    const files = ids ? ids.flatMap((id) => this.#files.get(id) ?? []) : (known?.files ?? [])
    const same = known && known.name === name && known.about === draft.about && known.text === draft.text && String(known.files.map((file) => file.id)) === String(files.map((file) => file.id))
    let past = known?.past ?? []
    if (known && !same) {
      const { name: was, about, text, agentId, at: when } = known
      past = [{ version: known.version, name: was, about, text, agentId, at: when }, ...past]
    }
    const version = draft.version + (same ? 0 : 1)
    this.#skills = replaced(this.#skills, { uses: 0, ...known, ...written, files, name, version, past, agentId: author, at: Date.now() })
    this.#proposals = this.#proposals.filter((one) => one.id !== answers)
    return this.#skill(draft.id)
  }
}
