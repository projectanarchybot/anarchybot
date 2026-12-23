<script lang="ts">
  import { onMount } from 'svelte'
  import { touch, useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { t } from '../lib/page-texts'
  import { more } from '../ui/moreIcons'
  import RowMenu from '../ui/RowMenu.svelte'
  import { pinItem } from './pin'

  /** What can be done with what a person said. `held`: asked for by a held finger. */
  let { conversation, messageId, held }: { conversation: ConversationView; messageId: string; held: boolean } = $props()

  const app = useApp()
  let menu = $state<ReturnType<typeof RowMenu>>()
  let own = $state<HTMLElement>()
  const items = $derived([{ ...pinItem(app, conversation, messageId), icon: more.pin }])

  export const open = () => menu?.open()

  // Built when it is first asked for, so it opens as it arrives.
  onMount(() => {
    if (held) return open()
    const button = own?.querySelector<HTMLButtonElement>('button[popovertarget]')
    button?.focus({ preventScroll: true })
    button?.click()
  })
</script>

<span class="contents" bind:this={own}>
  <RowMenu bind:this={menu} label={t.saidOptions} {items} size={32} look="muted" stays={touch.current} />
</span>
