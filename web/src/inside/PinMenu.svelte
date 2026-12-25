<script lang="ts">
  import { onMount } from 'svelte'
  import { touch, useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { linkItems } from '../conversation/linkItems'
  import { t } from '../lib/page-texts'
  import { more } from '../ui/moreIcons'
  import { openOnArrival } from '../ui/openOnArrival'
  import RowMenu from '../ui/RowMenu.svelte'
  import { favouriteItem, pinItem } from './pin'

  /** What can be done with what a person said. `held`: asked for by a held finger. */
  let { conversation, messageId, held }: { conversation: ConversationView; messageId: string; held: boolean } = $props()

  const app = useApp()
  let menu = $state<ReturnType<typeof RowMenu>>()
  let own = $state<HTMLElement>()
  let copied = $state(false)
  const items = $derived([
    { ...favouriteItem(app, conversation, messageId), icon: more.bookmark },
    { ...pinItem(app, conversation, messageId), icon: more.pin },
    ...linkItems(conversation.id, messageId, () => (copied = true)),
  ])

  export const open = () => menu?.open()

  onMount(() => openOnArrival(held, open, own))
</script>

<span class="contents" bind:this={own}>
  <RowMenu bind:this={menu} label={t.saidOptions} {items} size={32} look="muted" stays={touch.current} onopen={() => (copied = false)} />
</span>
<span class="sr-only" role="status">{copied ? t.kept.linkCopied : ''}</span>
