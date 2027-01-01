/** The files of the drawing, and what the app of the files does with them in the demo. */
import { Refusal, type ShelfChange, type FileEntry, type FileFolder, type FileShare, type FileSharing, type FilesQuestion, type FileThing, type HousePerson, type SentLink, type SheetCell, type SheetView, type TextFile } from '../protocol'
import { at, DAY, yesterday } from './data'
import { demoDocuments, DemoDocuments } from './documents'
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

const HOUSE: HousePerson[] = [
  { id: 'owner', name: 'Marina', role: 'owner' },
  { id: 'bia', name: 'Bia', role: 'member', roleName: 'Família' },
  { id: 'theo', name: 'Théo', role: 'viewer' },
]

/** What the drawing shows of the favourites, of what was opened lately and of the link of a file. */
const marked = (files: FileEntry[]): FileEntry[] => {
  const opened: Record<string, number> = { passagens: Date.now() - 5 * 60_000, roteiro: yesterday(21), convite: yesterday(20) }
  return files.map((one) => ({ ...one, openedAt: opened[one.id], favourite: one.id === 'roteiro' || undefined }))
}

export class DemoFiles {
  #folders: Omit<FileFolder, 'count'>[]
  #files: FileEntry[]
  #cells = rows()
  #texts = new Map<string, string>()
  #changes = new Map<string, ShelfChange[]>()
  #seq = 0
  #shares = new Map<string, FileShare[]>()
  #links = new Map<string, SentLink>()
  #documents = new DemoDocuments()

  /** Only the scenes of the drawings have files before the person brings one; `documents` adds those that are read, shown and drawn on. */
  constructor(drawing: boolean, documents: boolean) {
    this.#folders = drawing ? [{ id: 'viagem', name: 'Viagem', favourite: true, openedAt: yesterday(19) }, ...OTHERS] : []
    this.#files = drawing ? [...(documents ? demoDocuments() : []), ...marked(drawn()), ...filling()] : []
    if (!drawing) return
    this.#shares.set('viagem', [
      { person: 'bia', changes: true },
      { agent: 'dora', changes: false },
    ])
    this.#links.set('passagens', { link: 'https://casa.exemplo.com/p/8sK2pVq7', until: at(12, 0) + 7 * DAY, password: false, opened: 2, openedAt: at(11, 20) })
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
        if (!this.#documents.write(question.fileId, question.text)) this.#texts.set(question.fileId, question.text)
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
      case 'makeCommonFolder':
        this.#folders = replaced(this.#folders, { id: `common-${question.projectId}`, name: question.projectId, common: question.projectId })
        return undefined
      case 'takeFromCommon':
        this.#files = this.#files.map((one) => (one.id === question.fileId ? { ...one, shared: one.shared?.filter((folder) => folder !== question.folderId) } : one))
        return undefined
      case 'markFile':
        return this.#marked(question, { favourite: question.favourite })
      case 'openedFile':
        return this.#marked(question, { openedAt: Date.now() })
      case 'fileAccess':
        return this.#sharing(question)
      case 'setFileAccess':
        this.#shares.set(question.id, question.entries)
        return undefined
      case 'fileLink':
        return { linkable: true, link: this.#links.get(question.id) }
      case 'linkFile': {
        const had = this.#links.get(question.id)
        const days = question.days ?? (had ? undefined : 7)
        const link = {
          link: had?.link ?? 'https://casa.exemplo.com/p/4mZr9QxT',
          until: days === undefined ? had?.until : days === 0 ? undefined : Date.now() + days * DAY,
          password: question.password === undefined ? had?.password === true : question.password !== '',
          opened: had?.opened ?? 0,
          openedAt: had?.openedAt,
        }
        this.#links.set(question.id, link)
        return { linkable: true, link }
      }
      case 'unlinkFile':
        this.#links.delete(question.id)
        return undefined
      default:
        return this.#documents.answer(question, this.#found(question.fileId).name)
    }
  }

  #marked({ id, folder }: FileThing, mark: { favourite?: boolean; openedAt?: number }): void {
    const set = <Thing extends { id: string }>(one: Thing) => (one.id === id ? { ...one, ...mark } : one)
    if (folder) this.#folders = this.#folders.map(set)
    else this.#files = this.#files.map(set)
  }

  #sharing({ id, folder }: FileThing): FileSharing {
    const name = folder ? this.#folders.find((one) => one.id === id)?.name : this.#found(id).name
    if (name === undefined) throw new Refusal('missing')
    return { name, owner: 'owner', sets: true, entries: this.#shares.get(id) ?? [], house: HOUSE }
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
    const text = this.#texts.get(id) ?? this.#documents.text(id) ?? NOTES
    return this.#documents.told({ id, name, text, version: history[0]?.seq ?? 0, merged: false, history })
  }

  #changed(id: string, before: string, after: string, cell?: string): void {
    const change = { seq: ++this.#seq, at: Date.now(), person: 'owner', tab: 0, cell, before, after }
    this.#changes.set(id, [change, ...(this.#changes.get(id) ?? [])])
    this.#files = this.#files.map((one) => (one.id === id ? { ...one, at: change.at, changedBy: { ...one.changedBy, person: 'owner' } } : one))
  }
}
