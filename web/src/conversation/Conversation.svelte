<script lang="ts">
  import { untrack } from 'svelte'
  import { narrow, useApp, wide } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { list } from '../lib/format'
  import { t } from '../lib/texts'
  import BadgeStack from '../ui/BadgeStack.svelte'
  import Icon from '../ui/Icon.svelte'
  import AttachmentsCard from './AttachmentsCard.svelte'
  import ChangesCard from './ChangesCard.svelte'
  import ChangesDrawer from './ChangesDrawer.svelte'
  import Composer from './Composer.svelte'
  import { Follower, whenNear } from './follow'
  import MessageRow from './MessageRow.svelte'
  import Pills from './Pills.svelte'

  type Props = { conversation: ConversationView }
  let { conversation }: Props = $props()

  const app = useApp()
  const agents = $derived(app.agentsOf(conversation.agentIds))
  const names = $derived(list(agents.map((agent) => agent.name)))
  const totals = $derived.by(() => {
    const files = conversation.changes?.files ?? []
    return {
      added: files.reduce((sum, file) => sum + file.added, 0),
      removed: files.reduce((sum, file) => sum + file.removed, 0),
    }
  })

  const follower = new Follower(() => untrack(() => conversation.messages[0]?.id))

  let reviewing = $state(false)
  /** The agent the person wants to ask for a change, once the drawer is out of the way. */
  let asking: string | undefined
  let field = $state<HTMLTextAreaElement>()
  let files = $state<HTMLInputElement>()

  function send(text: string) {
    app.send(conversation, text)
    follower.toEnd()
  }

  /** Starts a sentence for the person to finish, keeping what they had written. */
  function startWith(text: string) {
    const draft = conversation.draft
    conversation.draft = draft === '' || draft.endsWith(' ') ? draft + text : `${draft} ${text}`
    field?.focus()
  }

  function see(messageId: string) {
    const row = document.getElementById(`message-${messageId}`)
    row?.scrollIntoView({ block: 'nearest' })
    row?.querySelector<HTMLElement>('section button')?.focus({ preventScroll: true })
  }
</script>

{#snippet pills()}<Pills {conversation} brief={!wide.current} onsee={see} />{/snippet}

<main
  class="flex h-full min-w-0 flex-1 flex-col mid:overflow-hidden mid:rounded-[24px] mid:border mid:border-line mid:bg-panel"
>
  <header class="flex h-[72px] flex-none items-center gap-3.5 px-6 max-mid:h-15 max-mid:gap-2.5 max-mid:px-3 mid:border-b mid:border-line">
    {#if narrow.current}
      <a href="#/" class="flex size-11 flex-none items-center justify-center rounded-full" aria-label={t.back}>
        <Icon name="chevronLeft" size={22} />
      </a>
    {/if}
    <div class="min-w-0 flex-1">
      <h1 class="truncate text-18 font-semibold max-mid:text-16">{conversation.title}</h1>
      <p class="truncate text-13 text-muted">
        {narrow.current ? names : t.teamIn(names, app.workspace?.project.name ?? '')}
      </p>
    </div>
    {#if !narrow.current}<BadgeStack {agents} />{/if}
    {#if !wide.current && conversation.changes}
      <button
        type="button"
        class="flex h-11 flex-none items-center gap-1.5 rounded-full border border-line bg-panel px-3.5 font-semibold tabular-nums"
        aria-label="{t.changes}: {t.addedRemoved(totals.added, totals.removed)}"
        onclick={() => (reviewing = true)}
      >
        <span class="text-green-ink">+{totals.added}</span>
        <span class="text-red-ink">−{totals.removed}</span>
      </button>
    {/if}
    {#if !narrow.current}
      <button
        type="button"
        class="flex size-10 flex-none items-center justify-center rounded-full border border-line"
        aria-label={t.callAgent}
        title={t.callAgent}
        onclick={() => startWith('@')}
      >
        <Icon name="userPlus" />
      </button>
    {/if}
  </header>

  {#key conversation}
    <div class="scroller" data-scroller {@attach follower.attach}>
      <div class="mx-auto flex min-h-full w-full max-w-[860px] flex-col justify-end gap-6 px-11 py-6 max-mid:gap-4 max-mid:px-4 max-mid:py-2">
        {#if conversation.hasOlder}
          {#key conversation.messages[0]}
            <p class="text-center text-13 text-muted" {@attach whenNear(() => void app.loadOlder(conversation))}>{t.loadingOlder}</p>
          {/key}
        {/if}
        {#each conversation.messages as message (message.id)}
          <MessageRow {message} onanswer={(answer) => app.answer(conversation, message.id, answer)} />
        {/each}
      </div>
    </div>
  {/key}

  <footer
    class="mx-auto flex w-full max-w-[908px] flex-none flex-col gap-2.5 px-6 pb-5 max-mid:px-3 max-mid:pt-2.5 max-mid:pb-[max(12px,env(safe-area-inset-bottom))]"
  >
    {#if !wide.current}{@render pills()}{/if}
    <Composer bind:draft={conversation.draft} bind:field onsend={send} onattach={() => files?.click()} />
  </footer>
</main>

{#if wide.current}
  <aside class="flex w-[300px] flex-none flex-col gap-3" aria-label={t.live}>
    {@render pills()}
    {#if conversation.changes}
      <ChangesCard changes={conversation.changes} {...totals} onopen={() => (reviewing = true)} />
    {/if}
    <AttachmentsCard attachments={conversation.attachments} onadd={() => files?.click()} />
  </aside>
{/if}

<input
  type="file"
  multiple
  hidden
  bind:this={files}
  onchange={(event) => {
    app.attach(conversation, [...(event.currentTarget.files ?? [])])
    event.currentTarget.value = ''
  }}
/>

{#if reviewing && conversation.changes}
  <ChangesDrawer
    {conversation}
    changes={conversation.changes}
    {...totals}
    onclose={() => (reviewing = false)}
    onaskchange={(name) => {
      asking = name
      reviewing = false
    }}
    onclosed={() => {
      if (asking) startWith(`@${asking} `)
      asking = undefined
    }}
  />
{/if}

<style>
  .scroller {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-width: thin;
    scrollbar-color: var(--line) transparent;
    /* The follower decides where to stay. Two of them would fight. */
    overflow-anchor: none;
  }
</style>
