<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { usd } from '../lib/format'
  import type { FlowSources, ItemSource } from '../lib/protocol'
  import { newId } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Icon from '../ui/Icon.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import Select from '../ui/Select.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import { fileSource, MOST_ITEMS, type FileSource } from './items'

  type Props = { flowId: string; onclose: () => void }
  let { flowId, onclose }: Props = $props()

  const app = useApp()
  const starting = new Asking()
  let sources = $state.raw<FlowSources>()
  /** `table:` and its id, `list:` and its place, or `file`. */
  let chosen = $state('')
  let file = $state.raw<FileSource>()
  let unreadable = $state(false)
  let atOnce = $state('3')
  let firstAlone = $state(true)
  let picker = $state<HTMLInputElement>()

  $effect(() => {
    app.ask({ type: 'flowSources', flowId }).then(
      (latest) => {
        sources = latest
        const [table] = latest.tables
        chosen = table ? `table:${table.id}` : latest.lists.length > 0 ? 'list:0' : ''
      },
      () => (sources = { tables: [], lists: [] }),
    )
  })

  const picked = $derived.by((): { source: ItemSource; name: string; about: string; rows: number } | undefined => {
    const [of, key] = chosen.split(':')
    if (of === 'table') {
      const table = sources?.tables.find((one) => one.id === key)
      return table && { source: { of: 'table', id: table.id }, name: table.name, about: t.flows.tableOf(app.agent(table.agentId).name, table.rows), rows: table.rows }
    }
    if (of === 'list') {
      const list = sources?.lists[Number(key)]
      return list && { source: { of: 'list', kind: list.kind, list: list.list }, name: list.list, about: t.flows.listOf(list.open), rows: list.open }
    }
    return file && { source: file, name: file.name, about: t.flows.fileOf(file.rows.length), rows: file.rows.length }
  })
  const tooMany = $derived((picked?.rows ?? 0) > MOST_ITEMS)

  function choose(value: string) {
    if (value === 'file' && !file) picker?.click()
    else if (value === 'other') picker?.click()
    else chosen = value
  }

  async function read(input: HTMLInputElement) {
    const [first] = input.files ?? []
    input.value = ''
    if (!first) return
    const found = fileSource(first.name, await first.text())
    unreadable = !found
    if (found) {
      file = found
      chosen = 'file'
    }
  }

  async function start() {
    if (!picked || picked.rows === 0 || tooMany) return
    const question = { type: 'runFlowItems', id: newId(), flowId, source: picked.source, atOnce: Number(atOnce), firstAlone } as const
    if (await starting.run(() => app.ask(question))) onclose()
  }
</script>

<Dialog title={t.flows.forEachTitle} submitLabel={t.flows.start} width={420} busy={starting.busy} {onclose} onsubmit={() => void start()}>
  <div class="flex flex-col gap-3.5">
    {#if starting.failure}<Alert>{starting.failure}</Alert>{/if}
    {#if unreadable}<Alert>{t.flows.badFile}</Alert>{/if}
    {#if tooMany}<Alert>{t.flows.tooMany(MOST_ITEMS)}</Alert>{/if}
    <div class="flex flex-col gap-2">
      <span class="font-medium" aria-hidden="true">{t.flows.source}</span>
      <!-- The row is the list itself, with what is chosen written over it in two lines. -->
      <span class="relative">
        <Select class="w-full [&_select]:h-15! [&_select]:pl-15! [&_select]:text-transparent [&_select_option]:text-ink" aria-label={t.flows.source} value={chosen} onchoose={choose}>
          {#if !picked}<option value="">{t.flows.chooseSource}</option>{/if}
          {#each sources?.tables ?? [] as table (table.id)}
            <option value="table:{table.id}">{table.name}, {t.flows.tableOf(app.agent(table.agentId).name, table.rows)}</option>
          {/each}
          {#each sources?.lists ?? [] as list, at (at)}
            <option value="list:{at}">{list.list}, {t.flows.listOf(list.open)}</option>
          {/each}
          {#if file && chosen === 'file'}<option value="file">{file.name}, {t.flows.fileOf(file.rows.length)}</option>{/if}
          <option value={chosen === 'file' ? 'other' : 'file'}>{t.flows.fileSource}</option>
        </Select>
        <span class="pointer-events-none absolute inset-y-0 right-10 left-3 flex items-center gap-3">
          <Icon name="layoutGrid" color="green" size={36} />
          <span class="flex min-w-0 flex-col">
            <span class="truncate font-semibold">{picked?.name ?? t.flows.chooseSource}</span>
            {#if picked}<span class="truncate text-13 text-muted">{picked.about}</span>{/if}
          </span>
        </span>
      </span>
      <input class="hidden" type="file" accept=".csv,.tsv,text/csv" aria-label={t.flows.chooseFile} bind:this={picker} onchange={(event) => void read(event.currentTarget)} />
    </div>
    <div class="flex flex-col gap-2">
      <span class="font-medium" aria-hidden="true">{t.flows.atATime}</span>
      <Segmented label={t.flows.atATime} options={['1', '3', '5'].map((value) => ({ value, label: value }))} fill bind:value={atOnce} />
      <p class="text-13 text-muted">{t.flows.atATimeNote}</p>
    </div>
    <SwitchLine name={t.flows.firstAlone} help={t.flows.firstAloneHelp} largerHelp get={() => firstAlone} set={(on) => (firstAlone = on)} />
    <p class="text-13 text-muted">
      {sources?.costUsd !== undefined && picked ? t.flows.shouldCost(usd(sources.costUsd * Math.min(picked.rows, MOST_ITEMS))) : t.flows.costLater}
    </p>
  </div>
</Dialog>
