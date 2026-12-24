<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { capitalized, dayOf } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { AutomationPast, AutomationPlan } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import { more } from '../ui/moreIcons'
  import Tag from '../ui/Tag.svelte'
  import TitledModal from '../ui/TitledModal.svelte'
  import { moment } from './words'

  type Props = {
    plan: AutomationPlan
    onclose: () => void
    /** Absent where no condition can be said. */
    onchange?: () => void
  }
  let { plan, onclose, onchange }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const words = $derived(t.automations)

  /** Told one by one before the rest is asked for. */
  const FIRST = 3
  const TONES = { would: 'green', maybe: 'yellow', no: 'field' } as const

  let past = $state.raw<AutomationPast>()
  let all = $state(false)

  /** The times it would have worked, or may have: what "see them" opens. */
  const matched = $derived(past?.entries.filter((entry) => entry.verdict !== 'no') ?? [])
  const rows = $derived(all ? matched : (past?.entries.slice(0, FIRST) ?? []))

  $effect(() => {
    void asking.run(async () => (past = await app.ask({ type: 'automationPast', automation: plan })))
  })
</script>

<TitledModal title={words.pastTitle} icon={{ name: more.history, color: 'blue' }} {onclose}>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  <div class="flex flex-col gap-1" role="status">
    {#if past}
      <p class="text-20 font-semibold">{words.pastCount(past.would)}</p>
      {#if past.maybe > 0}<p class="text-13 text-muted">{words.pastMaybe(past.maybe)}</p>{/if}
      {#if past.since !== undefined}<p class="text-13 text-muted">{words.pastSince(dayOf(past.since, now()))}</p>{/if}
    {/if}
  </div>
  {#if past}
    <ul class="flex flex-col">
      {#each rows as entry, at (at)}
        <li class="flex min-h-14 items-center gap-3 text-14">
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="truncate font-medium">{entry.title || words.untilDay(dayOf(entry.at, now()))}</span>
            <span class="text-13 text-muted">{capitalized(moment(entry.at, now()))}</span>
          </span>
          <Tag tone={TONES[entry.verdict]}>{words.verdicts[entry.verdict]}</Tag>
        </li>
      {/each}
    </ul>
  {/if}
  <div class="flex items-center justify-between gap-2">
    {#if !all && matched.length > rows.filter((entry) => entry.verdict !== 'no').length}
      <Button class="h-11 px-4.5" onclick={() => (all = true)}>{words.seeAll(matched.length)}</Button>
    {:else}
      <span></span>
    {/if}
    {#if onchange}<Button look="quiet" class="h-11 px-4.5" onclick={onchange}>{words.changeCondition}</Button>{/if}
  </div>
</TitledModal>
