/** The files of the drawing, and what the app of the files does with them in the demo. */
import { Refusal, type ShelfChange, type FileEntry, type FileFolder, type FilesQuestion, type SheetCell, type SheetView, type TextFile } from '../protocol'
import { newId } from '../route'
import { at, DAY, yesterday } from './data'
import { replaced, without } from './settings'

const file = (id: string, name: string, kind: FileEntry['kind'], when: number, more: Partial<FileEntry> = {}): FileEntry => ({
  id,
  name,
  extension: name.split('.').pop()!,
  kind,
  bytes: 24_000,
  at: when,
  made: false,
  conversationId: 'agenda',
  folder: 'viagem',
  ...more,
})

const drawn = (): FileEntry[] => [
  file('pousadas', 'Pousadas em Recife.xlsx', 'other', at(9, 14), { agentId: 'rui', changedBy: { person: 'owner' } }),
  file('roteiro', 'Roteiro de três dias.md', 'text', at(8, 50), { agentId: 'rui', changedBy: { person: 'owner', agent: 'rui' } }),
  file('passagens', 'Passagens.pdf', 'other', yesterday(18), { pages: 2 }),
  file('convite', 'Convite do jantar.png', 'image', yesterday(10), { agentId: 'dora', made: true }),
  file('mapa', 'Mapa dos bairros.png', 'image', at(10, 0) - 2 * DAY, { agentId: 'rui' }),
  file('levar', 'O que levar.txt', 'text', at(10, 0) - 10 * DAY, { agentId: 'dora' }),
]

/** The other folders of the drawing, with as many files as it counts in them. */
const OTHERS = [
  { id: 'casa', name: 'Casa', count: 19 },
  { id: 'faculdade', name: 'Faculdade', count: 14 },
  { id: 'contas', name: 'Contas', count: 9 },
]

const filling = (): FileEntry[] =>
  OTHERS.flatMap(({ id, name, count }) =>
    Array.from({ length: count }, (_, index) => file(`${id}-${index}`, `${name} ${index + 1}.pdf`, 'other', at(9, 0) - (20 + index) * DAY, { folder: id })),
  )

const text = (shown: string): SheetCell => ({ shown })
const number = (shown: string, typed?: string): SheetCell => ({ shown, typed, number: true })

const rows = (): SheetCell[][] => [
  [text('Pousada'), number('Preço'), number('Praia'), number('Nota')],
  [text('Pousada do Porto'), number('890'), number('200 m'), number('9,1')],
  [text('Hotel da Aurora'), number('640'), number('3 km'), number('8,4')],
  [text('Casa do Mar'), number('1.120', '1120'), number('50 m'), number('9,4')],
  [text('Recanto Azul'), number('720'), number('900 m'), number('8,0')],
  [text('Média'), number('842', '=AVERAGE(B2:B5)'), text(''), number('8,7', '=AVERAGE(D2:D5)')],
]

const NOTES = 'Dia 1: centro histórico.\nDia 2: praia e jantar.\nDia 3: museu pela manhã.'

export class DemoFiles {
  #folders: Omit<FileFolder, 'count'>[]
  #files: FileEntry[]
  #cells = rows()
  #texts = new Map<string, string>()
  #changes = new Map<string, ShelfChange[]>()
  #seq = 0

  /** Only the scene of the drawing has files before the person brings one. */
  constructor(drawing: boolean) {
    this.#folders = drawing ? [{ id: 'viagem', name: 'Viagem' }, ...OTHERS] : []
    this.#files = drawing ? [...drawn(), ...filling()] : []
  }

  add(id: string, brought: File): void {
    const kind = brought.type.startsWith('image/') ? 'image' : 'other'
    this.#files = [file(id, brought.name, kind, Date.now(), { bytes: brought.size, conversationId: undefined, folder: undefined }), ...this.#files]
  }

  answer(question: FilesQuestion): unknown {
    switch (question.type) {
      case 'files': {
        const wanted = question.search?.toLocaleLowerCase()
        return {
          folders: this.#folders.map((folder) => ({ ...folder, count: this.#files.filter((one) => one.folder === folder.id).length })),
          total: this.#files.length,
          files: this.#files.filter((one) => (!question.folder || one.folder === question.folder) && (!wanted || one.name.toLocaleLowerCase().includes(wanted))),
        }
      }
      case 'putFileFolder': {
        this.#folders = replaced(this.#folders, { id: question.id, name: question.name, parent: question.parent })
        return undefined
      }
      case 'removeFileFolder': {
        this.#folders = without(this.#folders, question.id)
        this.#files = this.#files.map((one) => (one.folder === question.id ? { ...one, folder: undefined } : one))
        return undefined
      }
      case 'moveFile':
        this.#files = this.#files.map((one) => (one.id === question.fileId ? { ...one, folder: question.folderId } : one))
        return undefined
      case 'sheet':
        return this.#sheet(question.fileId, question.from)
      case 'setCell': {
        const cell = this.#cells[question.row]?.[question.column]
        if (!cell) throw new Refusal('missing')
        this.#cells[question.row]![question.column] = { shown: question.value, number: cell.number }
        this.#changed(question.fileId, cell.shown, question.value, `${String.fromCharCode(65 + question.column)}${question.row + 1}`)
        return { id: question.fileId, copy: false }
      }
      case 'undoCell': {
        const [last, ...rest] = this.#changes.get(question.fileId) ?? []
        if (!last?.cell) throw new Refusal('missing')
        const column = last.cell.charCodeAt(0) - 65
        const row = Number(last.cell.slice(1)) - 1
        this.#cells[row]![column] = { ...this.#cells[row]![column]!, shown: last.before }
        this.#changes.set(question.fileId, rest)
        return undefined
      }
      case 'fileText':
        return this.#text(question.fileId)
      case 'saveText': {
        this.#changed(question.fileId, this.#text(question.fileId).text, question.text)
        this.#texts.set(question.fileId, question.text)
        return this.#text(question.fileId)
      }
      case 'restoreText': {
        const history = this.#changes.get(question.fileId) ?? []
        const text = question.seq === 0 ? history.at(-1)?.before : history.find((one) => one.seq === question.seq)?.after
        if (text === undefined) throw new Refusal('missing')
        this.#changed(question.fileId, this.#text(question.fileId).text, text)
        this.#texts.set(question.fileId, text)
        return this.#text(question.fileId)
      }
      case 'fileChanges':
        return this.#changes.get(question.fileId) ?? []
    }
  }

  #found(id: string): FileEntry {
    const found = this.#files.find((one) => one.id === id)
    if (!found) throw new Refusal('missing')
    return found
  }

  #sheet(id: string, from: number): SheetView {
    const { name } = this.#found(id)
    return {
      id,
      name,
      tabs: [],
      tab: 0,
      total: this.#cells.length,
      from,
      widths: [150, 100, 90, 84],
      merges: [],
      rows: this.#cells.slice(from),
      changed: this.#changes.get(id)?.[0] ?? (id === 'pousadas' ? { seq: 0, at: Date.now(), person: 'owner', tab: 0, cell: 'B3', before: '620', after: '640' } : undefined),
      copies: false,
    }
  }

  #text(id: string): TextFile {
    const { name } = this.#found(id)
    const history = this.#changes.get(id) ?? []
    return { id, name, text: this.#texts.get(id) ?? NOTES, version: history[0]?.seq ?? 0, merged: false, history }
  }

  #changed(id: string, before: string, after: string, cell?: string): void {
    const change = { seq: ++this.#seq, at: Date.now(), person: 'owner', tab: 0, cell, before, after }
    this.#changes.set(id, [change, ...(this.#changes.get(id) ?? [])])
    this.#files = this.#files.map((one) => (one.id === id ? { ...one, at: change.at, changedBy: { ...one.changedBy, person: 'owner' } } : one))
  }
}
