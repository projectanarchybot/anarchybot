<!-- The agenda of a meeting and what it agreed on, over a screen with no room for them beside. -->
<script lang="ts">
  import { t } from '../lib/page-texts'
  import type { Meeting } from '../lib/protocol'
  import TitledModal from '../ui/TitledModal.svelte'
  import Agenda from './Agenda.svelte'
  import Agreed from './Agreed.svelte'

  type Props = { meeting: Meeting; onclose: () => void }
  let { meeting, onclose }: Props = $props()

  const left = $derived(meeting.topics.filter((topic) => topic.state !== 'done').reduce((sum, topic) => sum + topic.minutes, 0))
</script>

<TitledModal title={t.meetings.agenda} {onclose}>
  <div class="flex min-h-0 flex-col gap-4 overflow-y-auto">
    <p class="text-13 text-muted">{t.meetings.left(left)}</p>
    <Agenda {meeting} />
    <h3 class="text-16 font-semibold">{t.meetings.agreed}</h3>
    <Agreed {meeting} />
  </div>
</TitledModal>
