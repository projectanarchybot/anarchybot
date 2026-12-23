<!-- The phone at the top of a group: where its meeting is marked and begun. -->
<script lang="ts">
  import { narrow } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { t } from '../lib/page-texts'
  import { meetingHref } from '../lib/route'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'

  type Props = { conversation: ConversationView }
  let { conversation }: Props = $props()
</script>

{#if !conversation.going}
  <IconButton icon={more.phone} label={t.meetings.start} size={narrow.current ? 44 : 40} iconSize={narrow.current ? 20 : 18} look={narrow.current ? 'bare' : 'outline'} href={meetingHref(conversation.id)} />
{/if}
