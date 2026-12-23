<script module lang="ts">
  import { lazy } from '../lib/lazy'

  const session = lazy(() => import('./session.svelte'))
  const voiceDialog = lazy(() => import('../voice/VoiceDialog.svelte'))
</script>

<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { t } from '../lib/page-texts'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'

  type Props = { conversation: ConversationView; agentId: string }
  let { conversation, agentId }: Props = $props()

  const app = useApp()
  /** The person wanted to call before the voice of calls was on. */
  let turningOn = $state(false)

  async function phone() {
    if (!app.workspace?.calls) return void (turningOn = true)
    const { startCall } = await session()
    startCall(app, conversation.id, agentId)
  }
</script>

<IconButton icon={more.phone} label={t.call.phone} size={narrow.current ? 44 : 40} iconSize={narrow.current ? 20 : 18} look={narrow.current ? 'bare' : 'outline'} onclick={phone} />

{#if turningOn}
  {#await voiceDialog() then { default: VoiceDialog }}<VoiceDialog onclose={() => (turningOn = false)} />{/await}
{/if}
