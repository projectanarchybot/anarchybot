<script lang="ts">
  import { tongueOf } from '../lib/tongue'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import type { ShelfChange, FileEntry, SheetCell, SheetView } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Segmented from '../ui/Segmented.svelte'

  type Props = {
    file: FileEntry
    rev: string
    onchange: (change?: ShelfChange) => void
    /** The cells chosen, as "B3" or "B2:C4". */
    onchoose: (cells: string) => void
    /** The change went to another file. */
    oncopy: (id: string) => void
  }
  let { file, rev, onchange, onchoose, oncopy }: Props = $props()

  const app = useApp()
  const doing = new Asking()
  const id = $props.id()

  /** Every row is as tall, so that only the ones on the screen are drawn, out of any number. */
  const ROW = 42
  /** Rows are asked for in blocks, and two are kept so that scrolling inside one asks nothing. */
  const BLOCK = 50
  const comma = tongueOf(t.language) !== 'en'

  let tab = $state('0')
  let top = $state(0)
  let height = $state(0)
  const first = $derived(Math.max(0, Math.floor(top / ROW) - 5))
  const last = $derived(Math.ceil((top + (height || 600)) / ROW) + 5)
  const from = $derived(Math.floor(first / BLOCK) * BLOCK)

  const read = latest(() => {
    void rev
    const asked = { type: 'sheet' as const, fileId: file.id, tab: Number(tab), from, count: 3 * BLOCK, comma }
    return () => app.ask(asked)
  })
  const sheet = $derived<SheetView | undefined>(read.value)
  $effect(() => onchange(sheet?.changed))

  const cellAt = (row: number, column: number): SheetCell | undefined => sheet?.rows[row - sheet.from]?.[column]
  const drawn = $derived.by(() => {
    if (!sheet) return []
    const start = Math.max(first, sheet.from)
    const end = Math.min(last, sheet.from + sheet.rows.length)
    return Array.from({ length: Math.max(0, end - start) }, (_, index) => start + index)
  })
  const width = $derived(sheet?.widths.reduce((sum, one) => sum + one, 0) ?? 0)

  function nameOf(column: number): string {
    let name = ''
    for (let left = column + 1; left > 0; left = Math.floor((left - 1) / 26)) name = String.fromCharCode(65 + ((left - 1) % 26)) + name
    return name
  }
  const address = (row: number, column: number) => `${nameOf(column)}${row + 1}`

  type At = { row: number; column: number }
  let at = $state<At>({ row: 0, column: 0 })
  /** The other corner, when several cells are chosen. */
  let corner = $state<At>()
  const inside = (row: number, column: number) => {
    const other = corner ?? at
    return (
      row >= Math.min(at.row, other.row) && row <= Math.max(at.row, other.row) && column >= Math.min(at.column, other.column) && column <= Math.max(at.column, other.column)
    )
  }

  /** What the person is writing, and what the cell showed when they began. */
  let writing = $state<{ value: string; seen: string }>()
  let note = $state<string>()
  let bar = $state<HTMLInputElement>()
  let scroller = $state<HTMLDivElement>()

  const current = $derived(cellAt(at.row, at.column))
  const value = $derived(writing?.value ?? current?.typed ?? current?.shown ?? '')

  function choose(next: At, extend = false) {
    if (extend) corner = next
    else {
      at = next
      corner = undefined
      writing = undefined
    }
    onchoose(corner ? `${address(at.row, at.column)}:${address(corner.row, corner.column)}` : address(at.row, at.column))
  }

  /** The merged cells that begin at this one, or cover it from the left. */
  const mergeAt = (row: number, column: number) =>
    sheet?.merges.find((one) => row >= one.row && row < one.row + one.rows && column >= one.column && column < one.column + one.columns)
  const hidden = (row: number, column: number) => (mergeAt(row, column)?.column ?? column) < column
  const widthOf = (row: number, column: number) => {
    const merge = mergeAt(row, column)
    return sheet!.widths.slice(column, column + (merge?.columns ?? 1)).reduce((sum, one) => sum + one, 0)
  }

  async function save() {
    const written = writing
    if (!written) return
    await doing.run(async () => {
      const saved = await app.ask({ type: 'setCell', fileId: file.id, tab: Number(tab), row: at.row, column: at.column, value: written.value, seen: written.seen, comma })
      writing = undefined
      note = saved.copy ? t.shelf.copied : saved.over === undefined ? undefined : t.shelf.over(saved.over)
      if (saved.copy) oncopy(saved.id)
    })
  }

  const STEPS: Record<string, At> = { ArrowUp: { row: -1, column: 0 }, ArrowDown: { row: 1, column: 0 }, ArrowLeft: { row: 0, column: -1 }, ArrowRight: { row: 0, column: 1 } }

  function pressed(event: KeyboardEvent) {
    if (!sheet) return
    if (event.key === 'Enter' || event.key === 'F2') {
      event.preventDefault()
      bar?.focus()
      return
    }
    const step = STEPS[event.key]
    if (!step) return
    event.preventDefault()
    const start = event.shiftKey ? (corner ?? at) : at
    const row = Math.min(sheet.total - 1, Math.max(0, start.row + step.row))
    const column = Math.min(sheet.widths.length - 1, Math.max(0, start.column + step.column))
    choose({ row, column }, event.shiftKey)
    // The chosen row is kept on the screen.
    if (scroller) scroller.scrollTop = Math.min(row * ROW, Math.max(scroller.scrollTop, (row + 2) * ROW - height))
  }

  function clicked(event: MouseEvent) {
    const cell = (event.target as HTMLElement).closest<HTMLElement>('[data-row]')
    if (cell) choose({ row: Number(cell.dataset.row), column: Number(cell.dataset.column) }, event.shiftKey)
  }
</script>

<form
  class="flex h-12 flex-none items-center gap-2.5 bg-field px-5"
  onsubmit={(event) => {
    event.preventDefault()
    void save()
  }}
>
  <span class="text-13 font-semibold text-muted">{address(at.row, at.column)}</span>
  <input
    class="min-w-0 flex-1 bg-transparent text-14 tabular-nums outline-none max-mid:text-16"
    aria-label={t.shelf.value}
    readonly={!app.participates}
    bind:this={bar}
    {value}
    oninput={(event) => (writing = { value: event.currentTarget.value, seen: writing?.seen ?? current?.shown ?? '' })}
    onkeydown={(event) => event.key === 'Escape' && (writing = undefined)}
  />
  <IconButton icon="cornerDownLeft" label={t.shelf.apply} size={32} iconSize={16} look="muted" type="submit" disabled={writing === undefined || doing.busy} />
</form>
{#if doing.failure ?? read.failure}<Alert class="mx-4 mt-2">{doing.failure ?? read.failure}</Alert>{/if}
{#if note ?? (sheet?.copies ? t.shelf.copies : undefined)}<p class="px-5 pt-2 text-13 text-muted" role="status">{note ?? t.shelf.copies}</p>{/if}

{#if sheet && sheet.tabs.length > 1}
  <div class="flex flex-none overflow-x-auto px-5 pt-3">
    <Segmented label={t.shelf.tabs} options={sheet.tabs.map((name, index) => ({ value: String(index), label: name }))} bind:value={tab} />
  </div>
{/if}

<div class="min-h-0 flex-1 overflow-auto pt-4 pl-5 max-mid:pl-3" bind:this={scroller} bind:clientHeight={height} onscroll={(event) => (top = event.currentTarget.scrollTop)}>
  {#if sheet}
    <div
      class="relative outline-none"
      role="grid"
      tabindex="0"
      aria-label={sheet.name}
      aria-rowcount={sheet.total}
      aria-colcount={sheet.widths.length}
      aria-multiselectable="true"
      aria-activedescendant="{id}-{at.row}-{at.column}"
      style:height="{sheet.total * ROW}px"
      style:width="{width}px"
      onclick={clicked}
      onkeydown={pressed}
    >
      {#each drawn as row (row)}
        <div class="absolute flex" style:top="{row * ROW}px" role="row" aria-rowindex={row + 1}>
          {#each sheet.widths as _, column (column)}
            {#if !hidden(row, column)}
              {const cell = $derived(cellAt(row, column))}
              <div
                id="{id}-{row}-{column}"
                class={[
                  'flex h-10.5 items-center overflow-hidden border-r border-b border-line px-2.5 text-13 whitespace-nowrap tabular-nums',
                  cell?.number && 'justify-end',
                  row === 0 && 'bg-field font-semibold',
                  inside(row, column) && 'shadow-[inset_0_0_0_2px_var(--blue)]',
                ]}
                style:width="{widthOf(row, column)}px"
                role={row === 0 ? 'columnheader' : 'gridcell'}
                aria-selected={inside(row, column)}
                data-row={row}
                data-column={column}
              >
                {cell?.shown ?? ''}
              </div>
            {/if}
          {/each}
        </div>
      {/each}
    </div>
  {/if}
</div>
