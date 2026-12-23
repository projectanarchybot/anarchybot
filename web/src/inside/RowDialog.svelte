<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { BotTable, TableRow } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Select from '../ui/Select.svelte'
  import TitledModal from '../ui/TitledModal.svelte'
  import { writtenCell } from './cells'

  /** A new row of a table, or one being changed. */
  /** `number` is where the row stands in the table. */
  type Props = { table: BotTable; row?: TableRow; number?: number; onclose: () => void }
  let { table, row, number = 0, onclose }: Props = $props()

  const app = useApp()
  // svelte-ignore state_referenced_locally
  const before = table.columns.map((column, place) => writtenCell(column, row?.cells[place] ?? null))
  let values = $state([...before])
  let failure = $state<string>()

  async function change(remove: boolean) {
    failure = undefined
    try {
      if (row && remove) await app.ask({ type: 'removeRows', tableId: table.id, ids: [row.id] })
      else {
        // Only what was changed is sent, so that what a bot wrote meanwhile stays.
        const changed = values.flatMap((value, place): [number, string][] => (value === before[place] ? [] : [[place, value]]))
        await app.ask({ type: 'putRows', tableId: table.id, rows: [{ id: row?.id, values: changed }] })
      }
      onclose()
    } catch (error) {
      failure = why(error)
    }
  }
</script>

<TitledModal title={row ? t.tables.change(number) : t.tables.newRow} {onclose}>
  <form
    class="flex min-h-0 flex-col gap-4"
    onsubmit={(event) => {
      event.preventDefault()
      void change(false)
    }}
  >
    <div class="flex min-h-0 flex-col gap-3 overflow-y-auto">
      {#each table.columns as column, place (column.name)}
        <label class="flex flex-col gap-1.5 text-13 font-medium">
          {column.name}
          {#if column.kind === 'yesno'}
            <Select value={values[place] ?? ''} onchoose={(chosen) => (values[place] = chosen)}>
              <option value=""></option>
              <option value="yes">{t.tables.yes}</option>
              <option value="no">{t.tables.no}</option>
            </Select>
          {:else}
            <input
              class="control h-11 text-15 font-normal max-mid:text-16"
              type={column.kind === 'date' ? 'date' : 'text'}
              inputmode={column.kind === 'number' || column.kind === 'money' ? 'decimal' : undefined}
              autocomplete="off"
              bind:value={values[place]}
            />
          {/if}
        </label>
      {/each}
    </div>
    {#if failure}<Alert>{failure}</Alert>{/if}
    <div class="flex gap-2">
      {#if row}<Button look="danger" onclick={() => void change(true)}>{t.tables.removeRow}</Button>{/if}
      <Button class="ml-auto h-10 px-4.5" look="quiet" onclick={onclose}>{t.cancel}</Button>
      <Button look="strong" type="submit">{t.inside.save}</Button>
    </div>
  </form>
</TitledModal>
