<!-- Beside a meeting going on: its agenda, what was put on the screen and what was agreed. -->
<script lang="ts">
  import { t } from '../lib/page-texts'
  import type { Meeting } from '../lib/protocol'
  import Blocks from '../live-pages/Blocks.svelte'
  import Agenda from './Agenda.svelte'
  import Agreed from './Agreed.svelte'
  import Controls from './Controls.svelte'

  /** `controls` where nothing else passes the word on or ends it, `headed` where the agenda is not already named above. */
  type Props = { meeting: Meeting; controls?: boolean; headed?: boolean }
  let { meeting, controls = true, headed = true }: Props = $props()

  const shown = $derived((meeting.shown ?? []).map((body, at) => ({ id: at + 1, body })))
</script>

<section class="aside-card gap-0.5!" aria-labelledby="meeting-agenda">
  <h2 class={headed ? 'flex h-8 items-center text-16 font-semibold' : 'sr-only'} id="meeting-agenda">{t.meetings.agenda}</h2>
  <Agenda {meeting} />
</section>
{#if shown.length > 0}
  <section class="flex flex-none flex-col gap-2" aria-labelledby="meeting-screen">
    <h2 class="flex h-8 items-center px-5 text-16 font-semibold" id="meeting-screen">{t.meetings.onScreen}</h2>
    <Blocks blocks={shown} small />
  </section>
{/if}
<section class="aside-card gap-0.5!" aria-labelledby="meeting-agreed">
  <h2 class="flex h-8 items-center text-16 font-semibold" id="meeting-agreed">{t.meetings.agreed}</h2>
  <Agreed {meeting} />
</section>
{#if controls}<Controls {meeting} />{/if}
