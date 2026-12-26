<script lang="ts">
  import { onMount } from 'svelte'
  import PlaceRow from '../anywhere/PlaceRow.svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { dateOf } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { Moments } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import Window from '../ui/Window.svelte'
  import DayHourFields, { clockOf, momentRefused, momentSaid } from './DayHourFields.svelte'

  type Props = { onclose: () => void }
  let { onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  let moments = $state.raw<Moments>()
  let day = $state(dateOf(Date.now()))
  let hour = $state(clockOf(Date.now()))
  /** The exact moment of a point taken, until a field is changed. */
  let taken = $state<number>()
  /** Said of a moment that cannot be gone back to. */
  let wrong = $state<string>()
  let going = $state(false)

  onMount(() => void asking.run(async () => (moments = await app.ask({ type: 'moments' }))))

  function take(at: number) {
    day = dateOf(at)
    hour = clockOf(at)
    taken = at
    wrong = undefined
  }

  function typed() {
    taken = undefined
    wrong = undefined
  }

  function go() {
    const at = taken ?? new Date(`${day}T${hour}`).getTime()
    wrong = momentRefused(at, moments)
    if (wrong === undefined) void asking.run(() => back(at))
  }

  async function back(at: number) {
    moments = await app.ask({ type: 'goBack', at })
    going = true
  }
</script>

<Window title={t.care.moments.title} {onclose} onsubmit={going ? onclose : go}>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  {#if going}
    <p role="status">{t.care.moments.going}</p>
  {:else}
    {#if moments?.went?.failed}<Alert>{t.care.moments.failed}</Alert>{/if}
    <DayHourFields bind:day bind:hour oninput={typed} />
    {#if wrong}<p class="text-13 text-red-ink" role="alert">{wrong}</p>{/if}
    {#if moments && moments.points.length > 0}
      <ul class="flex flex-col gap-2">
        {#each moments.points as point (point.at)}
          <PlaceRow title={t.care.moments.before(point.name)} detail={momentSaid(point.at)}>
            {#snippet start()}<IconTile icon={more.history} tone="blue" />{/snippet}
            {#snippet end()}
              <Button look="quiet" class="h-11 px-3" onclick={() => take(point.at)}>{t.care.moments.use}</Button>
            {/snippet}
          </PlaceRow>
        {/each}
      </ul>
    {/if}
    <p class="text-13 text-muted">{moments && moments.earliest === undefined ? t.care.moments.none : t.care.moments.note}</p>
  {/if}
  {#snippet actions()}
    {#if going}
      <Button look="quiet" onclick={onclose}>{t.close}</Button>
    {:else}
      <Button look="quiet" onclick={onclose}>{t.cancel}</Button>
      <Button look="strong" type="submit" aria-busy={asking.busy}>{t.care.moments.go}</Button>
    {/if}
  {/snippet}
</Window>
