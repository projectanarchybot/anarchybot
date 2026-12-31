<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { listenTo } from './listen'
  import { voiceOwn } from './own.svelte'
  import { player } from './player.svelte'

  /** Reads by itself each answer that ends while the conversation is on screen, for who asked for that. */
  let { conversation }: { conversation: ConversationView } = $props()

  const app = useApp()
  void voiceOwn.load(app)

  /** The answer seen being written, and in which conversation. */
  let writing: { in: string; id: string } | undefined

  $effect(() => {
    const open = conversation.messages.findLast((message) => message.open && message.agentId !== undefined)
    const done = writing
    writing = open && { in: conversation.id, id: open.id }
    if (!done || done.in !== conversation.id || done.id === open?.id) return
    untrack(() => {
      const message = conversation.message(done.id)
      // Who stopped an answer does not want to hear it, and a call already speaks.
      const stopped = conversation.activities.some((one) => one.agentId === message?.agentId && one.state === 'stopped')
      if (!message || message.open || message.isEmpty || stopped) return
      if (voiceOwn.value?.reads && !app.call && player.key !== message.id) listenTo(app, message.id)
    })
  })
</script>
