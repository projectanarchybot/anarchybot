<!-- The phone at the top of a group: where its meeting is marked and begun, and the way back to
one by voice that goes on. -->
<script module lang="ts">
  import { lazy } from '../lib/lazy'

  const session = lazy(() => import('../calls/session.svelte'))
</script>

<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { t } from '../lib/page-texts'
  import { meetingHref } from '../lib/route'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'

  type Props = { conversation: ConversationView }
  let { conversation }: Props = $props()

  const app = useApp()
  const going = $derived(conversation.going)

  async function join() {
    if (!going) return
    const { startCall } = await session()
    startCall(app, conversation.id, going.chair)
  }
</script>

{#if !going}
  <IconButton icon={more.phone} label={t.meetings.start} size={narrow.current ? 44 : 40} iconSize={narrow.current ? 20 : 18} look={narrow.current ? 'bare' : 'outline'} href={meetingHref(conversation.id)} />
{:else if app.workspace?.calls && !app.call}
  <IconButton icon={more.phone} label={t.meetings.join} size={narrow.current ? 44 : 40} iconSize={narrow.current ? 20 : 18} look={narrow.current ? 'bare' : 'outline'} onclick={join} />
{/if}
