<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import type { CallOutcome, RoutineCall, Workspace } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import Tag from '../ui/Tag.svelte'
  import { moment } from './words'

  /** Who called the routine of this id in the last 30 days, and what came of it. */
  let { workspace, id }: { workspace: Workspace; id: string } = $props()

  const app = useApp()
  const calls = latest(() => {
    // Each call that does something changes the team.
    void workspace
    const asked = id
    return () => app.ask({ type: 'routineCalls', id: asked })
  })

  type Came = 'did' | 'again' | 'refused' | 'not'
  const CAME: Record<CallOutcome, Came> = { ran: 'did', repeated: 'again', noProof: 'refused', wrongSecret: 'refused', off: 'refused', busy: 'refused', flowPaused: 'refused', skipped: 'not', full: 'not', held: 'not' }
  const TONES = { did: 'green', again: 'field', refused: 'red', not: 'field' } as const

  const why = ({ outcome, delivery }: RoutineCall): string =>
    outcome === 'ran' && delivery ? t.routinesPage.calls.ranNamed(delivery) : t.routinesPage.calls[outcome]
</script>

<section class="flex flex-col gap-2">
  <h2 class="font-medium">{t.routinesPage.calls.title}</h2>
  {#if calls.failure}<Alert>{calls.failure}</Alert>{/if}
  {#if calls.value}
    <ul class="flex flex-col gap-2">
      {#each calls.value as call, index (index)}
        {const came = $derived(CAME[call.outcome])}
        <li class="flex items-center gap-3">
          <IconTile icon={more.link} tone="blue" size={36} />
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="font-medium">{moment(call.at, roughNow())}</span>
            <span class="text-13 text-muted">{why(call)}</span>
          </span>
          <Tag tone={TONES[came]}>{t.routinesPage.calls[came]}</Tag>
        </li>
      {:else}
        <li class="text-13 text-muted">{t.routinesPage.calls.none}</li>
      {/each}
    </ul>
  {/if}
</section>
