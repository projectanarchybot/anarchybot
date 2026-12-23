<!-- Beside a meeting going on: its agenda, what was put on the screen and what was agreed. -->
<script lang="ts">
  import { t } from '../lib/page-texts'
  import type { Meeting } from '../lib/protocol'
  import Blocks from '../live-pages/Blocks.svelte'
  import { noteInk } from '../live-pages/values'
  import Agenda from './Agenda.svelte'
  import Agreed from './Agreed.svelte'
  import Controls from './Controls.svelte'

  /** `controls` where nothing else passes the word on or ends it, `headed` where the agenda is not already named above. */
  type Props = { meeting: Meeting; controls?: boolean; headed?: boolean }
  let { meeting, controls = true, headed = true }: Props = $props()

  const shown = $derived((meeting.shown ?? []).map((body, at) => ({ id: at + 1, body })))
  /** Numbers alone are lines of one card. A table or a chart is a card of its own. */
  const figures = $derived(shown.flatMap(({ body }) => (body.kind === 'numbers' ? body.items : [])))
  const wide = $derived(shown.filter(({ body }) => body.kind !== 'numbers'))
</script>

<section class="aside-card gap-0.5!" aria-labelledby="meeting-agenda">
  <h2 class={headed ? 'flex h-8 items-center text-16 font-semibold' : 'sr-only'} id="meeting-agenda">{t.meetings.agenda}</h2>
  <Agenda {meeting} />
</section>
{#if shown.length > 0}
  <section class="flex flex-none flex-col gap-3.5" aria-labelledby="meeting-screen">
    <div class={figures.length > 0 ? 'aside-card gap-0.5!' : 'px-5'}>
      <h2 class="flex h-8 items-center text-16 font-semibold" id="meeting-screen">{t.meetings.onScreen}</h2>
      <dl>
        {#each figures as figure, at (at)}
          <div class="flex min-h-11.5 items-center gap-3">
            <dt class="min-w-0 flex-1 break-words">{figure.label}</dt>
            {#if figure.note}<dd class={['text-13', noteInk(figure.tone)]}>{figure.note}</dd>{/if}
            <dd class="font-semibold">{figure.value}</dd>
          </div>
        {/each}
      </dl>
    </div>
    {#if wide.length > 0}<Blocks blocks={wide} small />{/if}
  </section>
{/if}
<section class="aside-card gap-0.5!" aria-labelledby="meeting-agreed">
  <h2 class="flex h-8 items-center text-16 font-semibold" id="meeting-agreed">{t.meetings.agreed}</h2>
  <Agreed {meeting} />
</section>
{#if controls}<Controls {meeting} />{/if}
