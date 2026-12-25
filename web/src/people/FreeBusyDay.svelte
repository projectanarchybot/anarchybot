<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { timeOfDay } from '../lib/format'
  import { latest } from '../lib/latest.svelte'
  import { dateOf } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Field from '../ui/Field.svelte'

  let { person }: { person: string } = $props()

  const app = useApp()
  let day = $state(dateOf(Date.now()))
  const busy = latest(() => {
    const [of, on] = [person, day]
    return on ? () => app.ask({ type: 'freeBusy', person: of, day: on }) : undefined
  })
</script>

<div class="flex flex-col gap-3">
  <Field label={t.freeBusy.day}>
    {#snippet children(field)}
      <input type="date" class="control h-12 max-mid:text-16" {...field} bind:value={day} />
    {/snippet}
  </Field>
  {#if busy.failure}<Alert>{busy.failure}</Alert>{/if}
  <ul class="flex flex-col gap-1" aria-live="polite">
    {#each busy.value ?? [] as stretch (stretch.from)}
      <li class="font-medium tabular-nums">{t.freeBusy.busy(t.agendaPage.between(timeOfDay(stretch.from), timeOfDay(stretch.to)))}</li>
    {:else}
      {#if busy.value}<li class="font-medium">{t.freeBusy.free}</li>{/if}
    {/each}
  </ul>
</div>
