<script lang="ts">
  import { untrack } from 'svelte'
  import ActivityPill from '../conversation/ActivityPill.svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { conversationHref } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'
  import { bare } from './address'
  import BrowserSide from './BrowserSide.svelte'
  import Clipboard from './Clipboard.svelte'
  import Notices from './Notices.svelte'
  import Ongoing from './Ongoing.svelte'
  import PhoneBrowser from './PhoneBrowser.svelte'
  import Screen from './Screen.svelte'
  import { BrowserSession } from './session.svelte'
  import Tabs from './Tabs.svelte'
  import Visited from './Visited.svelte'

  /** How long the room has to stay still before the page is laid out in it again. */
  const SETTLED_MS = 200

  type Props = { conversation: ConversationView }
  let { conversation }: Props = $props()

  const app = useApp()
  const session = new BrowserSession(app)
  let screen = $state<ReturnType<typeof Screen>>()
  /** What is being written in the address, while it is. */
  let typed = $state<string>()
  const listId = $props.id()
  // Without anything to offer the field stays a plain one.
  const offered = $derived(session.visited.length > 0 ? listId : undefined)

  const page = $derived(session.page)
  const agentId = $derived(page.agentId ?? conversation.agentIds.find((id) => app.agent(id).browses) ?? conversation.agentIds[0] ?? '')
  const agent = $derived(app.agent(agentId))
  const activity = $derived(conversation.activities.find((one) => one.agentId === page.agentId))
  const address = $derived(typed ?? bare(page.url))

  $effect(() => {
    const id = conversation.id
    return untrack(() => session.connect(id))
  })

  /** The call for a proof of being human that waits in this conversation. */
  const proof = $derived(app.workspace?.requests.find((one) => one.conversationId === conversation.id && one.approval.proof)?.approval.id)
  let taken: string | undefined
  // Who comes for a proof has the page in their hands at once. Only once for each call: who then
  // gives it back keeps it given.
  $effect(() => {
    if (!proof || proof === taken || !app.participates || !page.open) return
    taken = proof
    untrack(() => session.send({ type: 'take' }))
  })

  const leave = () => (location.hash = conversationHref(conversation.id))

  let room = $state.raw<{ width: number; height: number }>()
  const onroom = (width: number, height: number) => (room = { width, height })
  $effect(() => {
    if (!room) return
    const { width, height } = room
    const sizing = setTimeout(() => session.send({ type: 'size', width: Math.round(width), height: Math.round(height), scale: devicePixelRatio }), SETTLED_MS)
    return () => clearTimeout(sizing)
  })

  function go(event: SubmitEvent) {
    event.preventDefault()
    if (typed === undefined) return
    session.go(typed)
    typed = undefined
  }
</script>

{#if narrow.current}
  <PhoneBrowser {session} {agent} {activity} {onroom} {leave} />
{:else}
  <div class="flex min-h-0 min-w-0 flex-1 gap-3 max-wide:flex-col max-wide:overflow-y-auto">
    <main class="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden max-wide:min-h-[70%] max-wide:flex-none mid:rounded-[24px] mid:surface">
      <header class="flex flex-none items-center gap-1.5 border-b border-line px-3 py-3">
        <h1 class="sr-only">{t.browser.title}</h1>
        <IconButton icon={more.arrowLeft} label={t.browser.back} size={36} disabled={!page.canBack} onclick={() => session.send({ type: 'back' })} />
        <IconButton icon={more.arrowRight} label={t.browser.forward} size={36} disabled={!page.canForward} onclick={() => session.send({ type: 'forward' })} />
        <IconButton icon="retry" label={t.browser.reload} size={36} disabled={!page.open} onclick={() => session.send({ type: 'reload' })} />
        <form class="flex h-11 min-w-0 flex-1 items-center gap-2 rounded-full bg-field px-4" onsubmit={go}>
          {#if page.url.startsWith('https:')}<span class="flex text-muted"><Icon name={more.lock} size={14} /></span>{/if}
          <input
            class="min-w-0 flex-1 bg-transparent font-mono text-13"
            aria-label={t.browser.address}
            value={address}
            disabled={!page.open}
            autocomplete="off"
            autocapitalize="off"
            spellcheck="false"
            list={offered}
            onfocus={() => session.offerVisited()}
            oninput={(event) => (typed = event.currentTarget.value)}
            onblur={() => (typed = undefined)}
          />
          <Visited id={listId} addresses={session.visited} />
        </form>
        {#if page.open}<Tabs tabs={page.tabs} whole={page.whole} send={session.send} />{/if}
        {#if page.held}<Clipboard {session} center={() => screen?.center()} />{/if}
        <Button
          look="strong"
          class="flex h-10 items-center gap-2 px-4.5"
          disabled={!page.open}
          onclick={() => session.send({ type: page.held ? 'give' : 'take' })}
        >
          {#if !page.held}<Icon name={more.mousePointer} size={16} />{/if}
          {page.held ? t.browser.give : t.browser.take}
        </Button>
      </header>

      {#if page.held}<p class="flex-none bg-orange-soft px-4 py-2 text-13 text-orange-ink" role="status">{t.browser.held}</p>{/if}
      <Notices {session} />

      <Screen bind:this={screen} {page} {agent} pointing={session.pointing} bind:canvas={session.canvas} oninput={(input) => session.send({ type: 'input', input })} {onroom} />
    </main>

    <aside class="flex w-[320px] flex-none flex-col gap-3 overflow-y-auto max-wide:w-full max-wide:overflow-visible">
      {#if activity}
        <ActivityPill conversationId={conversation.id} {activity} />
      {/if}
      <Ongoing {session} {agent} />
      <BrowserSide {session} {agent} />
      <span class="flex-1"></span>
      <Button class="h-11 flex-none px-4.5" onclick={leave}>{t.browser.leave}</Button>
    </aside>
  </div>
{/if}
