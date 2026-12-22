<script lang="ts">
  import { untrack, type Component, type ComponentProps } from 'svelte'
  import type ActivityPill from '../conversation/ActivityPill.svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { stopwatch } from '../lib/format'
  import { connectBrowser } from '../lib/browserLine'
  import type { BrowserCommand, BrowserLine, BrowserState, BrowserTold } from '../lib/protocol'
  import { conversationHref } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'
  import Screen from './Screen.svelte'

  /** How long the room has to stay still before the page is laid out in it again. */
  const SETTLED_MS = 200

  type Props = {
    conversation: ConversationView
    /** Given by who holds the first screen: imported here, it would be split out of it, and weigh more. */
    Pill: Component<ComponentProps<typeof ActivityPill>>
  }
  let { conversation, Pill }: Props = $props()

  const app = useApp()

  let page = $state.raw<BrowserState>({
    type: 'state',
    agentId: null,
    url: '',
    title: '',
    canBack: false,
    canForward: false,
    loading: false,
    held: false,
    open: false,
    width: 1280,
    height: 800,
    mark: null,
    log: [],
  })
  let canvas = $state<HTMLCanvasElement>()
  let line = $state.raw<BrowserLine>()
  let there = $state(true)
  let text = $state<string>()
  let wrong = $state(false)
  /** What is being written in the address, while it is. */
  let typed = $state<string>()

  const agent = $derived(page.agentId ?? conversation.agentIds.find((id) => app.agent(id).browses) ?? conversation.agentIds[0] ?? '')
  const name = $derived(app.agent(agent).name)
  const activity = $derived(conversation.activities.find((one) => one.agentId === page.agentId))
  const address = $derived(typed ?? page.url.replace(/^https?:\/\//, ''))

  function told(said: BrowserTold) {
    if (said.type === 'state') page = app.participates ? said : { ...said, held: false }
    else if (said.type === 'text') text = said.text
    else if (said.type === 'notAddress') wrong = true
  }

  async function draw(jpeg: Blob, shown: () => void) {
    try {
      const bitmap = await createImageBitmap(jpeg)
      if (canvas) {
        canvas.width = bitmap.width
        canvas.height = bitmap.height
        canvas.getContext('2d')?.drawImage(bitmap, 0, 0)
      }
      bitmap.close()
    } finally {
      // The next one comes whether this one could be drawn or not.
      shown()
    }
  }

  $effect(() => {
    const id = conversation.id
    const events = { told, picture: (jpeg: Blob, shown: () => void) => void draw(jpeg, shown), connected: (now: boolean) => (there = now) }
    const opened = untrack(() => app.browserLine(id, events, connectBrowser))
    line = opened
    return () => opened.close()
  })

  const leave = () => (location.hash = conversationHref(conversation.id))
  const send = (command: BrowserCommand) => line?.send(command)

  let room = $state.raw<{ width: number; height: number }>()
  $effect(() => {
    // The page is laid out for who acts in it, never for who only looks.
    if (!room || !line || !app.participates) return
    const { width, height } = room
    const sizing = setTimeout(() => send({ type: 'size', width: Math.round(width), height: Math.round(height), scale: devicePixelRatio }), SETTLED_MS)
    return () => clearTimeout(sizing)
  })

  function go(event: SubmitEvent) {
    event.preventDefault()
    if (typed === undefined) return
    wrong = false
    send({ type: 'go', url: typed })
    typed = undefined
  }
</script>

<div class="flex min-h-0 min-w-0 flex-1 gap-3 max-wide:flex-col max-wide:overflow-y-auto">
  <main class="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden max-wide:min-h-[70%] max-wide:flex-none mid:rounded-[24px] mid:surface">
    <header class="flex flex-none items-center gap-1.5 border-b border-line px-3 py-3 max-mid:flex-wrap">
      <h1 class="sr-only">{t.browser.title}</h1>
      {#if app.participates}
        <IconButton icon={more.arrowLeft} label={t.browser.back} size={narrow.current ? 44 : 36} disabled={!page.canBack} onclick={() => send({ type: 'back' })} />
        <IconButton icon={more.arrowRight} label={t.browser.forward} size={narrow.current ? 44 : 36} disabled={!page.canForward} onclick={() => send({ type: 'forward' })} />
        <IconButton icon="retry" label={t.browser.reload} size={narrow.current ? 44 : 36} disabled={!page.open} onclick={() => send({ type: 'reload' })} />
      {/if}
      <form class="flex h-11 min-w-0 flex-1 items-center gap-2 rounded-full bg-field px-4 max-mid:order-last max-mid:basis-full" onsubmit={go}>
        {#if page.url.startsWith('https:')}<span class="flex text-muted"><Icon name={more.lock} size={14} /></span>{/if}
        <input
          class="min-w-0 flex-1 bg-transparent font-mono text-13"
          aria-label={t.browser.address}
          value={address}
          disabled={!page.open}
          readonly={!app.participates}
          autocomplete="off"
          autocapitalize="off"
          spellcheck="false"
          oninput={(event) => (typed = event.currentTarget.value)}
          onblur={() => (typed = undefined)}
        />
      </form>
      {#if app.participates}
        <Button
          look="strong"
          class="flex h-10 items-center gap-2 px-4.5 max-mid:h-11"
          disabled={!page.open}
          onclick={() => send({ type: page.held ? 'give' : 'take' })}
        >
          {#if !page.held}<Icon name={more.mousePointer} size={16} />{/if}
          {page.held ? t.browser.give : t.browser.take}
        </Button>
      {/if}
    </header>

    {#if !there}<Alert>{t.browser.lost}</Alert>{/if}
    {#if wrong}<Alert>{t.browser.notAddress}</Alert>{/if}
    {#if page.held}<p class="flex-none bg-orange-soft px-4 py-2 text-13 text-orange-ink" role="status">{t.browser.held}</p>{/if}

    <!-- Kept on screen without a page too: its room is what the page will be laid out in. -->
    <div class="relative flex min-h-0 flex-1 flex-col">
      <Screen {page} agentName={name} bind:canvas oninput={(input) => send({ type: 'input', input })} onroom={(width, height) => (room = { width, height })} />
      {#if !page.open}
        <p class="absolute inset-0 flex items-center justify-center bg-panel p-6 text-center text-muted">{t.browser.empty(name)}</p>
      {/if}
    </div>
  </main>

  <aside class="flex w-[320px] flex-none flex-col gap-3 overflow-y-auto max-wide:w-full max-wide:overflow-visible max-mid:px-3 max-mid:pb-3">
    {#if activity}
      <Pill conversationId={conversation.id} {activity} />
    {/if}

    <section class="card flex-none" aria-labelledby="did">
      <h2 id="did" class="text-15 font-semibold">{t.browser.did(name)}</h2>
      {#if page.log.length === 0}
        <p class="text-13 text-muted">{t.browser.nothing}</p>
      {:else}
        <ol class="flex flex-col gap-2.5">
          {#each page.log as { deed, on, ok, afterMs }, index (index)}
            <li class="flex items-center gap-2.5 text-14">
              <span class="flex w-5 flex-none justify-center">
                {#if ok === null}
                  <span class="size-2.5 rounded-full bg-orange"></span>
                {:else}
                  <span class={['flex size-5 flex-none items-center justify-center rounded-full text-white', ok ? 'bg-green' : 'bg-red']}>
                    <Icon name={ok ? 'check' : 'x'} size={12} />
                  </span>
                {/if}
              </span>
              <span class={['min-w-0 flex-1 truncate', ok === null && 'font-semibold']}>
                {t.browser.deeds[deed][ok === null ? 0 : 1]} {on}
                {#if ok === false}<span class="sr-only">({t.browser.failed})</span>{/if}
              </span>
              <span class="flex-none text-12 text-muted tabular-nums">{stopwatch(afterMs)}</span>
            </li>
          {/each}
        </ol>
      {/if}
    </section>

    <section class="card flex-none" aria-labelledby="stops">
      <h2 id="stops" class="flex items-center gap-2 text-15 font-semibold">
        <span class="flex text-orange-ink"><Icon name="hand" size={18} /></span>{t.browser.stops(name)}
      </h2>
      <p class="text-13 text-muted">{t.browser.stopsText}</p>
    </section>

    <!-- What a picture cannot give to who does not see it. -->
    <details class="card flex-none" ontoggle={(event) => event.currentTarget.open && send({ type: 'read' })}>
      <summary class="cursor-pointer text-15 font-semibold">{t.browser.read}</summary>
      {#if text !== undefined}<pre class="command mt-3 max-h-80">{text}</pre>{/if}
    </details>

    <span class="flex-1"></span>
    <Button class="h-11 flex-none px-4.5" onclick={leave}>{t.browser.leave}</Button>
  </aside>
</div>
