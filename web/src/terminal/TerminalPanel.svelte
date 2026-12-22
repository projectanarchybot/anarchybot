<script lang="ts">
  import { tick, untrack } from 'svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { Terminals } from '../lib/protocol'
  import { settingsHref } from '../lib/route'
  import { t } from '../lib/texts'
  import { words } from '../lib/words/panels'
  import Alert from '../ui/Alert.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import { showTerminal } from './xterm'

  const app = useApp()
  const asking = new Asking()

  let terminals = $state.raw<Terminals>()
  let current = $state<string>()
  let tabs = $state<HTMLElement>()

  const projectId = $derived(app.workspace?.project?.id)

  function keep(next: Terminals) {
    terminals = next
    if (next.opened) current = next.opened
    else if (!current || !next.list.includes(current)) current = next.list.at(-1)
  }

  const add = () => asking.run(async () => keep(await app.ask({ type: 'openTerminal', cols: 80, rows: 24 })))
  const end = (id: string) => asking.run(async () => keep(await app.ask({ type: 'closeTerminal', id })))

  /** Someone with no terminal here yet came to use one. */
  async function arrive() {
    await asking.run(async () => keep(await app.ask({ type: 'terminals' })))
    if (terminals?.on && terminals.list.length === 0) await add()
  }

  $effect(() => {
    if (projectId === undefined) return
    // Only another project starts over: what arriving reads and writes is not to run this again.
    untrack(() => {
      current = undefined
      terminals = undefined
      void arrive()
    })
  })

  const nameOf = (index: number) => (index === 0 ? words.terminal.yours : words.terminal.another(index + 1))

  /** Its shell ended, or it was ended from somewhere else. */
  async function ended() {
    await asking.run(async () => keep(await app.ask({ type: 'terminals' })))
    if (terminals?.list.length === 0) app.leavePanel('terminal')
  }

  async function leave() {
    await tick()
    tabs?.querySelector<HTMLElement>('[aria-selected=true]')?.focus()
  }

  function view(id: string) {
    return (host: HTMLElement) =>
      showTerminal(host, {
        connect: (events) => app.terminalLine(id, events),
        resized: (cols, rows) => void app.ask({ type: 'resizeTerminal', id, cols, rows }).catch(() => {}),
        leave: () => void leave(),
        ended: () => void ended(),
      }).dispose
  }
</script>

<!-- Dark in both themes, as terminals are drawn. -->
<section
  class="flex min-h-0 flex-1 flex-col overflow-hidden surface always-dark bg-window! text-ink mid:rounded-[24px]"
  aria-label={t.panelNames.terminal}
>
  <header class="flex flex-none items-center gap-1 px-2.5 py-2">
    {#if narrow.current}<IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} onclick={() => app.leavePanel('terminal')} />{/if}
    <div class="flex min-w-0 flex-1 items-center gap-1 overflow-x-auto" role="tablist" aria-label={t.panelNames.terminal} bind:this={tabs}>
      {#each terminals?.list ?? [] as id, index (id)}
        {const selected = $derived(id === current)}
        <span class={['flex h-9 flex-none items-center rounded-xl max-mid:h-11', selected && 'bg-field']}>
          <button
            type="button"
            role="tab"
            aria-selected={selected}
            class={['flex h-full items-center gap-2.5 rounded-xl px-3.5 text-13 font-medium', !selected && 'text-muted']}
            onclick={() => (current = id)}
          >
            <Icon name="squareTerminal" size={16} />
            {nameOf(index)}
          </button>
          {#if selected && (terminals?.list.length ?? 0) > 1}
            <IconButton icon="trash" label={words.terminal.end(nameOf(index))} size={32} iconSize={14} onclick={() => void end(id)} />
          {/if}
        </span>
      {/each}
    </div>
    {#if terminals?.on}
      <IconButton icon="plus" label={words.terminal.add} size={narrow.current ? 44 : 36} onclick={() => void add()} />
    {/if}
    {#if !narrow.current}
      <IconButton icon="x" label={words.terminal.close} size={36} onclick={() => app.leavePanel('terminal')} />
    {/if}
  </header>

  {#if asking.failure}<Alert class="mx-4 mb-2">{asking.failure}</Alert>{/if}
  {#if !terminals}
    {#if asking.busy}<Spinner label={t.panelNames.terminal} />{/if}
  {:else if !terminals.on}
    <div class="flex flex-col items-start gap-2 px-5 py-4">
      <p>{words.terminal.off}</p>
      <a class="font-medium text-blue-ink underline" href={settingsHref('acesso')}>{words.terminal.turnOn}</a>
    </div>
  {:else if current}
    <p class="sr-only">{words.terminal.leave}</p>
    <div class="min-h-0 flex-1 px-4.5 pb-3">
      {#key current}
        <div class="h-full overflow-hidden font-mono" {@attach view(current)}></div>
      {/key}
    </div>
  {/if}
</section>
