/**
 * The documents of the demonstration: one that waits for a yes, slides, a board with the notes of
 * the drawing and a board with thousands of pieces, to be measured.
 */
import { changed } from '../../files/board/model'
import type { DocumentApproval, BoardView, FileEntry, FilesQuestion, BoardPiece, Slide, SlidesView, TextFile, BoardTone } from '../protocol'
import { at } from './data'

/** A board of the demonstration is a document of the person, where a photo of theirs can go. */
const document = (id: string, name: string, agentId: string): FileEntry => ({
  id,
  name,
  extension: name.split('.').pop()!,
  kind: 'text',
  bytes: 4_000,
  at: at(9, 30),
  made: true,
  agentId,
  conversationId: name.endsWith('.board') ? undefined : 'agenda',
  changedBy: { agent: agentId },
})

export const demoDocuments = (): FileEntry[] => [
  document('regras', 'Regras da casa.md', 'dora'),
  document('recife', 'Recife em 4 dias.slides', 'rui'),
  document('festa', 'Festa da Bia.board', 'dora'),
  document('mural', 'Mural grande.board', 'nina'),
]

const RULES = '# Regras da casa\n\nQuem chega por último confere as janelas e apaga as luzes.\n\n## Cozinha\n\n- A louça não passa a noite na pia.\n- O lixo sai às terças e às sextas.'
const NEW_RULES = `${RULES}\n- Quem acaba o café põe na lista.`

const SLIDES = `# Recife em 4 dias
Família Souza, janeiro
notes: Começar pelo que o Théo mais quer ver.
# Dia 1
- Chegada às 9:30
- Centro histórico à tarde
notes: O hotel guarda as malas até as 14:00.
# Dia 2
- Praia cedo
- Jantar às 19:00
# Dia 3
- Museu pela manhã
- Mercado antes de voltar`

const TEXTS: Record<string, string> = { regras: RULES, recife: SLIDES }

const note = (id: string, x: number, y: number, tone: BoardTone, text: string): BoardPiece => ({ id, kind: 'note', x, y, w: 116, h: 84, tone, text })

const PARTY = () => [
  note('bolo', 20, 24, 'amber', 'Quem leva o bolo?'),
  note('salao', 156, 60, 'pink', 'Dora vê o preço do salão'),
  note('convite', 40, 150, 'blue', 'Convite até dia 5'),
  note('musica', 204, 184, 'green', 'Música: lista da Bia'),
]

/** As many pieces as the board has to move without a stutter, a fifth of them lines and drawings. */
const WALL = 2000
const wall = (): BoardPiece[] =>
  Array.from({ length: WALL }, (_, index) => {
    const x = (index % 50) * 132
    const y = Math.floor(index / 50) * 100
    const tone = (['amber', 'pink', 'blue', 'green'] as const)[index % 4]!
    if (index % 10 === 0) return { id: `p${index}`, kind: 'line', x, y, tone: 'plain', points: [0, 0, 100, 60] }
    if (index % 10 === 5) return { id: `p${index}`, kind: 'draw', x, y, tone: 'plain', points: [0, 30, 20, 0, 50, 40, 80, 10, 110, 50] }
    return note(`p${index}`, x, y, tone, `Papel ${index}`)
  })

/** The slides of a text, told as the server tells them. */
function slidesOf(text: string): Slide[] {
  return text
    .split(/^(?=# )/m)
    .filter(Boolean)
    .map((part) => {
      const [first = '', ...rest] = part.split('\n').filter((line) => line.trim() !== '')
      return {
        title: first.replace(/^# /, ''),
        lines: rest.filter((line) => !line.startsWith('notes:')).map((line) => ({ text: line.replace(/^- /, ''), item: line.startsWith('- ') })),
        notes: rest.flatMap((line) => (line.startsWith('notes:') ? [line.slice(6).trim()] : [])),
      }
    })
}

type Board = { version: number; pieces: BoardPiece[] }

export class DemoDocuments {
  #approvals = new Map<string, DocumentApproval>([['regras', { waits: true, version: 3, mine: true, pending: NEW_RULES, by: { agent: 'dora' } }]])
  #approved = new Map<string, string>()
  #places = new Map<string, number>()
  #boards = new Map<string, Board>()

  /** What the file holds, before anything is written over it here. */
  text(id: string): string | undefined {
    return this.#approved.get(id) ?? TEXTS[id]
  }

  /** The text as who opens it is told: with what waits and where they stopped. */
  told(text: TextFile): TextFile {
    return { ...text, approval: this.#approvals.get(text.id), place: this.#places.get(text.id) }
  }

  /** Keeps what is written over a marked document waiting. Says whether it did. */
  write(id: string, text: string): boolean {
    const approval = this.#approvals.get(id)
    if (!approval) return false
    const version = approval.waits ? approval.version : approval.version + 1
    this.#approvals.set(id, { ...approval, waits: true, version, pending: text, by: undefined, note: undefined })
    return true
  }

  #board(id: string): Board {
    let board = this.#boards.get(id)
    if (!board) this.#boards.set(id, (board = { version: 1, pieces: id === 'festa' ? PARTY() : id === 'mural' ? wall() : [] }))
    return board
  }

  #view(id: string, name: string, since?: number): BoardView {
    const { version, pieces } = this.#board(id)
    const full = since !== version
    const here = id === 'festa' ? [{ agent: 'dora', x: 250, y: 136 }] : []
    return { id, name, version, full, pieces: full ? pieces : [], removed: [], here, writable: true, pictures: [] }
  }

  #slides(id: string, name: string, waiting: boolean): SlidesView {
    const approval = this.#approvals.get(id)
    const text = (waiting ? approval?.pending : undefined) ?? this.text(id) ?? ''
    return { id, name, version: 0, slides: slidesOf(text), approval }
  }

  answer(question: FilesQuestion, name: string): unknown {
    switch (question.type) {
      case 'askApproval':
        if (!this.#approvals.has(question.fileId)) this.#approvals.set(question.fileId, { waits: false, version: 1, mine: true })
        return undefined
      case 'approveFile': {
        const approval = this.#approvals.get(question.fileId)
        if (approval?.pending !== undefined) this.#approved.set(question.fileId, approval.pending)
        if (approval) this.#approvals.set(question.fileId, { waits: false, version: approval.version, mine: true })
        return undefined
      }
      case 'askAdjustment': {
        const approval = this.#approvals.get(question.fileId)
        if (approval) this.#approvals.set(question.fileId, { ...approval, note: question.note })
        return undefined
      }
      case 'dropApproval': {
        const pending = this.#approvals.get(question.fileId)?.pending
        if (pending !== undefined) this.#approved.set(question.fileId, pending)
        this.#approvals.delete(question.fileId)
        return undefined
      }
      case 'keepPlace':
        this.#places.set(question.fileId, question.place)
        return undefined
      case 'fileSlides':
        return this.#slides(question.fileId, name, question.waiting === true)
      case 'fileBoard':
        return this.#view(question.fileId, name, question.since)
      case 'changeBoard': {
        const board = this.#board(question.fileId)
        board.pieces = changed(board.pieces, { put: question.put ?? [], removed: question.removed ?? [] })
        board.version += 1
        return undefined
      }
    }
  }
}
