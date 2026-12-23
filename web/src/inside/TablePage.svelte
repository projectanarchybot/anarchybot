<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import type { TableRow } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import { CHATS, tablesHref } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Confirm from '../ui/Confirm.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'
  import RowMenu from '../ui/RowMenu.svelte'
  import { shownCell } from './cells'
  import InsidePage from './InsidePage.svelte'
  import RowDialog from './RowDialog.svelte'

  /** One table of a bot, where a person reads and changes what the bot keeps in it. */
  let { id }: { id: string } = $props()

  /** Rows drawn at once; a table may have thousands. */
  const PAGE = 100

  const app = useApp()
  const asked = latest(() => {
    void app.workspace?.tablesRev
    const wanted = id
    return () => app.ask({ type: 'table', id: wanted })
  })
  const table = $derived(asked.value?.table)
  const rows = $derived(asked.value?.rows ?? [])
  let shown = $state(PAGE)
  let changing = $state.raw<{ row?: TableRow; number?: number }>()
  let removing = $state(false)
  let failure = $state<string>()

  const back = $derived(table ? tablesHref(table.agentId) : CHATS)

  async function download(name: string) {
    failure = undefined
    try {
      const file = await app.ask({ type: 'tableCsv', id: name, language: t.language })
      const link = document.createElement('a')
      link.href = URL.createObjectURL(new Blob([file.text], { type: 'text/csv;charset=utf-8' }))
      link.download = file.name
      link.click()
      URL.revokeObjectURL(link.href)
    } catch (error) {
      failure = why(error)
    }
  }

  async function remove() {
    removing = false
    const gone = back
    try {
      await app.ask({ type: 'removeTable', id })
      location.hash = gone
    } catch (error) {
      failure = why(error)
    }
  }
</script>

{#snippet menu()}
  {#if table}
    <RowMenu
      label={t.conversationMenu.more}
      items={[
        { name: t.tables.download, icon: more.download, chosen: () => void download(id) },
        ...(app.participates ? [{ name: t.tables.remove, icon: 'trash' as const, danger: true, chosen: () => (removing = true) }] : []),
      ]}
    />
  {/if}
{/snippet}

<InsidePage title={table?.name ?? t.tables.title} sub={table ? app.agent(table.agentId).name : ''} {back} aside={menu}>
  {#if asked.failure ?? failure}<Alert>{asked.failure ?? failure}</Alert>{/if}
  {#if table}
    {#if rows.length === 0}
      <p class="py-6 text-center text-muted">{t.tables.emptyTable}</p>
    {:else}
      <!-- svelte-ignore a11y_no_noninteractive_tabindex (reachable by keyboard so it can be scrolled) -->
      <div class="overflow-x-auto rounded-[22px] surface p-2" role="region" aria-label={table.name} tabindex="0">
        <table class="min-w-full text-13">
          <thead>
            <tr>
              {#each table.columns as column (column.name)}
                <th class="px-3 py-2 text-left font-medium whitespace-nowrap text-muted">{column.name}</th>
              {/each}
              {#if app.participates}<th></th>{/if}
            </tr>
          </thead>
          <tbody>
            {#each rows.slice(0, shown) as row, at (row.id)}
              <tr class="border-t border-line">
                {#each table.columns as column, place (column.name)}
                  <td class={['max-w-70 px-3 py-2 align-top tabular-nums [overflow-wrap:anywhere]', column.kind !== 'text' && 'whitespace-nowrap']}>{shownCell(column, row.cells[place] ?? null)}</td>
                {/each}
                {#if app.participates}
                  <td class="w-0"><IconButton icon="pencil" label={t.tables.change(at + 1)} look="muted" size={32} iconSize={16} onclick={() => (changing = { row, number: at + 1 })} /></td>
                {/if}
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      {#if rows.length > shown}<Button class="h-11 flex-none px-4.5" onclick={() => (shown += PAGE)}>{t.inside.more}</Button>{/if}
    {/if}
    {#if app.participates}<Button class="h-11 flex-none self-start px-4.5" onclick={() => (changing = {})}>{t.tables.addRow}</Button>{/if}
  {/if}
</InsidePage>

{#if table && changing}<RowDialog {table} row={changing.row} number={changing.number} onclose={() => (changing = undefined)} />{/if}
{#if removing && table}
  <Confirm icon="trash" title={t.tables.remove} text={t.tables.removeText} confirmLabel={t.tables.remove} onconfirm={() => void remove()} oncancel={() => (removing = false)} />
{/if}
