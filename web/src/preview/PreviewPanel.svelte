<script lang="ts">
  import { computerSaid } from '../lib/computer'
  import { untrack } from 'svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { remembered } from '../lib/storage'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { readAddress, writeAddress, type AppAddress } from './address'
  import { more } from '../ui/moreIcons'

  const app = useApp()
  const computer = $derived(computerSaid(app.workspace))
  const asking = new Asking()
  // Apart, so that an address typed while the ports are looked for is not dropped.
  const looking = new Asking()

  let on = $state(true)
  let ports = $state.raw<number[]>([])
  /** What is in the frame, and the address that showed it, which is good once. */
  let shown = $state.raw<AppAddress & { url: string }>()
  let written = $state('')
  let wrong = $state(false)
  let phone = $state(false)

  const projectId = $derived(app.workspace?.project?.id)
  const keptKey = $derived(`preview:${projectId}`)

  async function show(address: AppAddress) {
    wrong = false
    written = writeAddress(address)
    shown = undefined
    const done = await asking.run(async () => {
      const url = await app.ask({ type: 'openPreview', ...address })
      shown = { ...address, url }
    })
    if (done) remembered.write(keptKey, written)
  }

  async function arrive() {
    await looking.run(async () => {
      const found = await app.ask({ type: 'previewPorts' })
      on = found.on
      ports = found.ports
    })
    const kept = readAddress(remembered.read(keptKey) ?? '')
    if (on && kept && !written) await show(kept)
  }

  $effect(() => {
    if (projectId === undefined) return
    untrack(() => {
      shown = undefined
      written = ''
      void arrive()
    })
  })

  function submit() {
    const address = readAddress(written)
    if (address) void show(address)
    else wrong = true
  }

  /** The window is opened by the press itself, or the browser would hold it back. */
  async function openApart({ port, path }: AppAddress) {
    const apart = window.open('about:blank', '_blank')
    if (!apart) return
    apart.opener = null
    const done = await asking.run(async () => apart.location.replace(await app.ask({ type: 'openPreview', port, path })))
    if (!done) apart.close()
  }
</script>

<section
  class={['flex min-h-0 flex-col overflow-hidden surface mid:rounded-[24px]', narrow.current ? 'flex-1' : 'w-[420px] flex-none max-wide:w-[340px]']}
  aria-label={t.panelNames.preview}
>
  <header class="flex flex-none items-center gap-1.5 px-2.5 py-3">
    {#if narrow.current}<IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} onclick={() => app.leavePanel('preview')} />{/if}
    <IconButton icon="retry" label={t.preview.reload} size={36} disabled={!shown} onclick={() => shown && void show(shown)} />
    <form
      class="flex h-9 min-w-0 flex-1 items-center gap-2 rounded-full bg-field px-3.5 max-mid:h-11"
      onsubmit={(event) => {
        event.preventDefault()
        submit()
      }}
    >
      <span class={['size-2 flex-none rounded-full', shown ? 'bg-green' : 'bg-outline']} aria-hidden="true"></span>
      <input
        class="min-w-0 flex-1 bg-transparent text-13 max-mid:text-16"
        aria-label={t.preview.address}
        aria-invalid={wrong}
        placeholder={t.preview.placeholder}
        autocapitalize="off"
        spellcheck="false"
        disabled={!on}
        bind:value={written}
      />
    </form>
    <span class={['flex rounded-full', phone && 'bg-field']}>
      <IconButton icon={more.smartphone} label={t.preview.phone} size={36} pressed={phone} onclick={() => (phone = !phone)} />
    </span>
    <IconButton icon={more.externalLink} label={t.preview.apart} size={36} disabled={!shown} onclick={() => shown && void openApart(shown)} />
    {#if !narrow.current}
      <IconButton icon="x" label={t.preview.close} size={36} onclick={() => app.leavePanel('preview')} />
    {/if}
  </header>

  <div class="flex min-h-0 flex-1 flex-col items-center justify-center gap-3 overflow-auto bg-field">
    {#if wrong}<Alert class="mx-4">{t.preview.wrong(computer.of)}</Alert>{/if}
    {#if asking.failure ?? looking.failure}<Alert class="mx-4">{asking.failure ?? looking.failure}</Alert>{/if}
    {#if !on}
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
    {:else if !asking.busy && !looking.busy}
      {#if ports.length > 0}
        <p class="font-medium">{t.preview.pick}</p>
        <ul class="flex flex-wrap justify-center gap-2 px-6">
          {#each ports as port (port)}
            <li><Button onclick={() => void show({ port, path: '/' })}>localhost:{port}</Button></li>
          {/each}
        </ul>
      {:else}
        <p class="max-w-80 px-6 text-center text-muted">{t.preview.none}</p>
      {/if}
    {/if}
  </div>
</section>
