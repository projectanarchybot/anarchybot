<script lang="ts">
  import { tick } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { whole, type ConversationView, type MessageView } from '../lib/conversation.svelte'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import Markdown from '../ui/Markdown.svelte'
  import { folded } from './folding'

  type Props = { conversation: ConversationView; message: MessageView }
  let { conversation, message }: Props = $props()

  const app = useApp()
  // Decided once, so that nothing folds under who is reading when something newer arrives.
  const { long, opened } = (() => {
    const long = folded(message.blocks)
    const awaited = conversation.messages.at(-1) === message
    if (awaited) whole.add(message.id)
    return { long, opened: awaited || whole.has(message.id) }
  })()

  let open = $state(opened)
  let rest = $state<HTMLElement>()

  function show() {
    open = true
    whole.add(message.id)
  }

  async function showAll() {
    show()
    await tick()
    // The button pressed is gone.
    rest?.focus({ preventScroll: true })
  }

  // What a search or a link lands on is opened.
  $effect(() => {
    if (app.marked === message.id) show()
  })
</script>

{#if !long || opened}
  <Markdown blocks={message.blocks} cards />
{:else}
  <Markdown blocks={long.head} cards />
  {#if !open}
    <div class="flex items-center gap-2.5">
      <Button class="flex h-11 items-center gap-2 px-4" onclick={showAll}>{t.long.all}<Icon name="chevronDown" size={16} /></Button>
      <span class="text-13 text-muted">{t.long.more(long.pages)}</span>
    </div>
  {/if}
  <!-- Hidden this way, the search of the browser still finds what is in it, and opens it. -->
  <div class="outline-none" tabindex="-1" bind:this={rest} hidden={open ? false : 'until-found'} onbeforematch={show}>
    <Markdown blocks={long.rest} cards />
  </div>
{/if}
