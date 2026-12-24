<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { ColumnKind } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import { newId, tableHref } from '../lib/route'
  import { homeCurrency } from '../things/money'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Select from '../ui/Select.svelte'

  /** A table a person makes for one bot: a name and its columns. */
  type Props = { agentId: string; onclose: () => void }
  let { agentId, onclose }: Props = $props()

  const KINDS: ColumnKind[] = ['text', 'number', 'money', 'date', 'yesno']
  const MOST_COLUMNS = 20

  const app = useApp()
  let name = $state('')
  let columns = $state<{ name: string; kind: ColumnKind }[]>([{ name: '', kind: 'text' }])
  let failure = $state<string>()

  async function create() {
    failure = undefined
    const id = newId()
    try {
      const sent = columns.map((column) => (column.kind === 'money' ? { ...column, currency: homeCurrency() } : column))
      await app.ask({ type: 'putTable', id, agentId, name, columns: sent })
      location.hash = tableHref(id)
    } catch (error) {
      failure = why(error)
    }
  }
</script>

<Dialog title={t.tables.make} submitLabel={t.tables.create} width={420} {onclose} onsubmit={() => void create()}>
  <div class="flex flex-col gap-4">
    <input class="control h-11 max-mid:text-16" autocomplete="off" required aria-label={t.tables.name} placeholder={t.tables.name} bind:value={name} />
    <ul class="flex flex-col gap-2">
      {#each columns as column, place (place)}
        <li class="flex gap-2">
          <input class="control h-11 min-w-0 flex-1 max-mid:text-16" autocomplete="off" required aria-label={t.tables.column(place + 1)} placeholder={t.tables.column(place + 1)} bind:value={column.name} />
          <Select look="chip" class="flex-none self-center" aria-label={t.tables.kind} value={column.kind} onchoose={(chosen) => (column.kind = chosen as ColumnKind)}>
            {#each KINDS as kind (kind)}<option value={kind}>{t.tables.kinds[kind]}</option>{/each}
          </Select>
        </li>
      {/each}
    </ul>
    {#if columns.length < MOST_COLUMNS}
      <Button class="h-11 flex-none self-start px-4" onclick={() => columns.push({ name: '', kind: 'text' })}>{t.tables.addColumn}</Button>
    {/if}
    {#if failure}<Alert>{failure}</Alert>{/if}
  </div>
</Dialog>
