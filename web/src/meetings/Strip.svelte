<!-- Where the meeting of a group is, under its title, when there is no room for it beside. -->
<script lang="ts">
  import { t } from '../lib/page-texts'
  import type { Meeting } from '../lib/protocol'
  import IconButton from '../ui/IconButton.svelte'
  import TitledModal from '../ui/TitledModal.svelte'
  import Agenda from './Agenda.svelte'
  import Agreed from './Agreed.svelte'
  import Controls from './Controls.svelte'

  type Props = { meeting: Meeting }
  let { meeting }: Props = $props()

  const at = $derived(meeting.topics.findIndex((topic) => topic.state === 'now'))
  const left = $derived(meeting.topics.filter((topic) => topic.state !== 'done').reduce((sum, topic) => sum + topic.minutes, 0))
  let seen = $state(false)
</script>

<section class="flex flex-col gap-2 px-6 pb-4 max-mid:px-4 max-mid:pt-1.5 max-mid:pb-3.5" aria-label={t.meetings.going}>
  <div class="flex items-center gap-2">
    <p class="min-w-0 flex-1 truncate text-13 text-muted tabular-nums">
      {at < 0 ? meeting.title : t.meetings.place(meeting.topics[at]!.title, at + 1, meeting.topics.length)}
    </p>
    <IconButton icon="menu" label={t.meetings.seeAgenda} size={44} look="outline" onclick={() => (seen = true)} />
  </div>
  <Controls {meeting} />
</section>

{#if seen}
  <TitledModal title={t.meetings.agenda} onclose={() => (seen = false)}>
    <div class="flex min-h-0 flex-col gap-4 overflow-y-auto">
      <p class="text-13 text-muted">{t.meetings.left(left)}</p>
      <Agenda {meeting} />
      <h3 class="text-16 font-semibold">{t.meetings.agreed}</h3>
      <Agreed {meeting} />
    </div>
  </TitledModal>
{/if}
