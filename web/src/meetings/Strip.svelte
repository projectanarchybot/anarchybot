<!-- Where the meeting of a group is, under its title, when there is no room for it beside. -->
<script lang="ts">
  import { t } from '../lib/page-texts'
  import type { Meeting } from '../lib/protocol'
  import IconButton from '../ui/IconButton.svelte'
  import AgendaDialog from './AgendaDialog.svelte'
  import Controls from './Controls.svelte'
  import { placeOf } from './words'

  type Props = { meeting: Meeting }
  let { meeting }: Props = $props()

  let seen = $state(false)
</script>

<section class="flex flex-col gap-2 px-6 pb-4 max-mid:px-4 max-mid:pt-1.5 max-mid:pb-3.5" aria-label={t.meetings.going}>
  <div class="flex items-center gap-2">
    <p class="min-w-0 flex-1 truncate text-13 text-muted tabular-nums">
      {placeOf(meeting)}
    </p>
    <IconButton icon="menu" label={t.meetings.seeAgenda} size={44} look="outline" onclick={() => (seen = true)} />
  </div>
  <Controls {meeting} />
</section>

{#if seen}<AgendaDialog {meeting} onclose={() => (seen = false)} />{/if}
