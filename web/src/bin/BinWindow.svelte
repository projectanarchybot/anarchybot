<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { t } from '../lib/page-texts'
  import type { BinEntry, BinKind, BinMissing, BinQuestion } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Confirm from '../ui/Confirm.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Icon from '../ui/Icon.svelte'
  import type { IconSource } from '../ui/icons'
  import { more } from '../ui/moreIcons'
  import RowMenu from '../ui/RowMenu.svelte'
  import SearchField from '../ui/SearchField.svelte'
  import type { AgentColor } from '../lib/protocol'

  type Props = { onclose: () => void; /** Told how many are left, each time they change. */ counted: (count: number) => void }
  let { onclose, counted }: Props = $props()

  const DAY = 24 * 60 * 60 * 1000
  /** How long the server keeps what was removed. */
  const KEPT_DAYS = 30

  const LOOKS: Record<BinKind, { icon: IconSource; color: AgentColor | 'red' }> = {
    conversation: { icon: more.messages, color: 'orange' },
    bot: { icon: 'users', color: 'violet' },
    routine: { icon: 'alarmClock', color: 'blue' },
    automation: { icon: 'zap', color: 'orange' },
    flow: { icon: 'waypoints', color: 'pink' },
    note: { icon: 'bookOpen', color: 'violet' },
    page: { icon: 'bookOpen', color: 'violet' },
    livePage: { icon: 'appWindow', color: 'orange' },
    folder: { icon: 'folder', color: 'yellow' },
    file: { icon: more.fileText, color: 'red' },
    thing: { icon: 'listChecks', color: 'yellow' },
  }

  const app = useApp()
  const asking = new Asking()

  let entries = $state.raw<BinEntry[]>()
  let text = $state('')
  /** What the last one brought back, said until something else is done. */
  let said = $state.raw<{ name: string; missing: BinMissing[] }>()
  /** What is asked about before it goes for good: one of them, or all. */
  let going = $state.raw<BinEntry | 'all'>()

  const nameOf = (entry: BinEntry) => entry.name || t.bin.untitled

  const found = $derived(entries?.filter((entry) => nameOf(entry).toLocaleLowerCase().includes(text.trim().toLocaleLowerCase())))

  function detail(entry: BinEntry) {
    const days = Math.max(1, Math.ceil((entry.at + KEPT_DAYS * DAY - now()) / DAY))
    const by = entry.by ? `${t.bin.by(entry.by)}, ` : ''
    return `${t.bin.kinds[entry.kind]}, ${by}${t.bin.leaves(days)}`
  }

  function show(left: BinEntry[]) {
    entries = left
    counted(left.length)
  }

  const ask = (question: Extract<BinQuestion, { type: 'bin' | 'binErase' | 'binEmpty' }>) => asking.run(async () => show(await app.ask(question)))

  onMount(() => void ask({ type: 'bin' }))

  function back(entry: BinEntry) {
    said = undefined
    void asking.run(async () => {
      const { missing } = await app.ask({ type: 'binBack', id: entry.id })
      said = { name: nameOf(entry), missing }
      show(await app.ask({ type: 'bin' }))
    })
  }

  function confirmed() {
    const gone = going!
    going = undefined
    said = undefined
    void ask(gone === 'all' ? { type: 'binEmpty' } : { type: 'binErase', id: gone.id })
  }
</script>

<Dialog title={t.bin.door} width={420} {onclose} onsubmit={onclose}>
  <div class="flex flex-col gap-3">
    <SearchField label={t.bin.search} bind:value={text} />
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    <div role="status">
      {#if said}
        <p class="text-13">{t.bin.cameBack(said.name)}</p>
        {#each said.missing as missing (missing)}<p class="text-13 text-muted">{t.bin.missing[missing]}</p>{/each}
      {/if}
    </div>
    {#if found}
      {#if found.length === 0}
        <p class="text-13 text-muted">{entries?.length ? t.bin.noneFound : t.bin.none}</p>
      {:else}
        <ul class="flex flex-col gap-1">
          {#each found as entry (entry.id)}
            <!-- What does not leave room for the words goes under them, as on a phone. -->
            <li class="flex min-h-16 flex-wrap items-center gap-x-3 gap-y-1">
              <Icon name={LOOKS[entry.kind].icon} color={LOOKS[entry.kind].color} size={36} />
              <span class="flex min-w-0 flex-1 basis-30 flex-col max-mid:basis-40">
                <span class="leading-5 font-semibold wrap-anywhere">{nameOf(entry)}</span>
                <span class="text-13 text-muted">{detail(entry)}</span>
              </span>
              <span class="ml-auto flex items-center gap-1">
                <Button class="h-11 px-4" aria-label="{t.bin.back}: {nameOf(entry)}" inert={asking.busy} onclick={() => back(entry)}>{t.bin.back}</Button>
                <RowMenu label="{t.bin.erase}: {nameOf(entry)}" items={[{ name: t.bin.erase, icon: 'trash', danger: true, chosen: () => (going = entry) }]} />
              </span>
            </li>
          {/each}
        </ul>
      {/if}
    {/if}
    <p class="text-13 text-muted">{t.bin.note}</p>
  </div>
  {#snippet actions()}
    {#if entries?.length}<Button look="quiet" onclick={() => (going = 'all')}>{t.bin.empty}</Button>{/if}
    <Button onclick={onclose}>{t.close}</Button>
  {/snippet}
</Dialog>

{#if going}
  <Confirm
    icon="trash"
    title={going === 'all' ? t.bin.emptyTitle : t.bin.eraseTitle(nameOf(going))}
    text={going === 'all' ? t.bin.emptyText(entries?.length ?? 0) : t.bin.final}
    confirmLabel={going === 'all' ? t.bin.empty : t.bin.erase}
    onconfirm={confirmed}
    oncancel={() => (going = undefined)}
  />
{/if}
