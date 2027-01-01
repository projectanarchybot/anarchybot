<script lang="ts">
  import { untrack } from 'svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { remembered } from '../lib/storage'
  import type { PreviewPorts } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'

  const app = useApp()
  const asking = new Asking()
  // Apart, so that an app chosen while they are looked for is not dropped.
  const looking = new Asking()
  const pickHint = $props.id()

  /** The apps of the project that are open, and what those with a title call themselves. */
  let found = $state.raw<PreviewPorts>({ on: true, ports: [] })
  /** What is in the frame, and the address that showed it, which is good once. */
  let shown = $state.raw<{ port: number; url: string }>()
  let phone = $state(false)
  /** What was open at the last look: one that is not among them was just started. */
  let known: number[] | undefined

  /** How long between two looks while the panel is in sight. */
  const LOOK_EVERY = 3000

  const projectId = $derived(app.workspace?.project?.id)
  const keptKey = $derived(`preview:${projectId}`)
  const nameOf = (port: number) => found.names?.[port] ?? t.preview.unnamed(found.ports.indexOf(port) + 1)

  async function show(port: number) {
    shown = undefined
    const done = await asking.run(async () => {
      const url = await app.ask({ type: 'openPreview', port, path: '/' })
      shown = { port, url }
    })
    if (done) remembered.write(keptKey, String(port))
  }

  async function look() {
    let started: number | undefined
    await looking.run(async () => {
      found = await app.ask({ type: 'previewPorts' })
      started = known && found.ports.find((port) => !known?.includes(port))
      known = found.ports
    })
    if (!found.on) return
    const kept = Number(remembered.read(keptKey))
    if (started !== undefined) await show(started)
    else if (!shown && !asking.busy && found.ports.includes(kept)) await show(kept)
  }

  $effect(() => {
    if (projectId === undefined) return
    untrack(() => {
      shown = undefined
      known = undefined
      void look()
    })
    const again = setInterval(() => {
      if (document.visibilityState === 'visible' && !looking.busy) void look()
    }, LOOK_EVERY)
    return () => clearInterval(again)
  })

  /** The list again, and what was being shown is no longer opened by itself. */
  function choose() {
    remembered.write(keptKey, '')
    shown = undefined
  }

  /** The window is opened by the press itself, or the browser would hold it back. */
  async function openApart(port: number) {
    const apart = window.open('about:blank', '_blank')
    if (!apart) return
    apart.opener = null
    const done = await asking.run(async () => apart.location.replace(await app.ask({ type: 'openPreview', port, path: '/' })))
    if (!done) apart.close()
  }
</script>

<section
  class={['flex min-h-0 flex-col overflow-hidden surface mid:rounded-[24px]', narrow.current ? 'flex-1' : 'w-[420px] flex-none max-wide:w-[340px]']}
  aria-label={t.panelNames.preview}
>
  <header class="flex flex-none items-center gap-1.5 px-2.5 py-3">
    {#if narrow.current}<IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} onclick={() => app.leavePanel('preview')} />{/if}
    <IconButton icon="retry" label={t.preview.reload} size={36} disabled={!shown} onclick={() => shown && void show(shown.port)} />
    <button
      type="button"
      class="flex h-9 min-w-0 flex-1 items-center gap-2 rounded-full bg-field px-3.5 text-left max-mid:h-11"
      disabled={!shown}
      aria-describedby={shown ? pickHint : undefined}
      onclick={choose}
    >
      <span class={['size-2 flex-none rounded-full', shown ? 'bg-green' : 'bg-outline']} aria-hidden="true"></span>
      <span class="truncate text-13 max-mid:text-16">{shown ? nameOf(shown.port) : t.preview.apps}</span>
    </button>
    <span id={pickHint} hidden>{t.preview.pick}</span>
    <span class={['flex rounded-full', phone && 'bg-field']}>
      <IconButton icon={more.smartphone} label={t.preview.phone} size={36} pressed={phone} onclick={() => (phone = !phone)} />
    </span>
    <IconButton icon={more.externalLink} label={t.preview.apart} size={36} disabled={!shown} onclick={() => shown && void openApart(shown.port)} />
    {#if !narrow.current}
      <IconButton icon="x" label={t.preview.close} size={36} onclick={() => app.leavePanel('preview')} />
    {/if}
  </header>

  <div class="flex min-h-0 flex-1 flex-col items-center justify-center gap-3 overflow-auto bg-field">
    {#if asking.failure ?? looking.failure}<Alert class="mx-4">{asking.failure ?? looking.failure}</Alert>{/if}
    {#if !found.on}
      <p class="max-w-80 px-6 text-center text-muted">{t.preview.off}</p>
    {:else if shown}
      <!-- Scripts, forms and its own storage: what an app needs, and nothing that reaches out of its frame. -->
      <iframe
        class={[
          'border-0 bg-white',
          phone && !narrow.current ? 'h-[600px] max-h-[calc(100%-32px)] w-80 rounded-3xl shadow-[0_12px_32px_#0000001f]' : 'size-full',
        ]}
        title={t.preview.frame}
        src={shown.url}
        sandbox="allow-scripts allow-same-origin allow-forms"
        referrerpolicy="no-referrer"
      ></iframe>
    {:else if !asking.busy}
      {#if found.ports.length > 0}
        <p class="font-medium">{t.preview.pick}</p>
        <ul class="flex flex-wrap justify-center gap-2 px-6">
          {#each found.ports as port (port)}
            <li><Button onclick={() => void show(port)}>{nameOf(port)}</Button></li>
          {/each}
        </ul>
      {:else}
        <p class="max-w-80 px-6 text-center text-muted">{t.preview.none}</p>
      {/if}
    {/if}
  </div>
</section>
