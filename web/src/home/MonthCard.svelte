<script lang="ts">
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { Agent, Month } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import { saveMonth } from './monthImage'

  /** The month of the person in four numbers, which only they see. */
  type Props = { month: Month; from: number; main: Agent }
  let { month, from, main }: Props = $props()

  const saving = new Asking()
  let card = $state<HTMLElement>()

  const name = $derived(new Intl.DateTimeFormat(t.language, { month: 'long' }).format(from))
  const title = $derived(t.yourMonth.title(name))
  const numbers = $derived<[number, string][]>([
    [month.answers, t.yourMonth.answers(month.answers)],
    [month.tasks, t.yourMonth.tasks(month.tasks)],
    [month.routines, t.yourMonth.routines(month.routines)],
    [month.noted, t.yourMonth.noted(month.noted)],
  ])

  function save() {
    const drawn = card
    if (!drawn) return
    const picture = { title, numbers, bots: t.yourMonth.bots(month.bots), name: `anarchy-${new Date(from).toLocaleDateString('sv').slice(0, 7)}.png` }
    void saving.run(() => saveMonth(drawn, picture))
  }
</script>

<section class="flex flex-none flex-col gap-3 rounded-3xl surface p-5" aria-labelledby="month" bind:this={card}>
  <div class="flex items-center gap-3">
    <Bot agent={main} size={52} state="done" />
    <div class="min-w-0 flex-1">
      <h2 class="text-20 font-semibold" id="month">{title}</h2>
      <p class="text-13 text-muted">{t.yourMonth.bots(month.bots)}</p>
    </div>
  </div>
  <dl class="grid grid-cols-2 gap-2.5">
    {#each numbers as [value, label] (label)}
      <!-- Read the label and then the number, and drawn the other way about. -->
      <div class="flex flex-col-reverse justify-end rounded-[18px] bg-field p-3.5">
        <dt class="text-13 text-muted">{label}</dt>
        <dd class="text-22 font-semibold tabular-nums">{value}</dd>
      </div>
    {/each}
  </dl>
  {#if saving.failure}<Alert>{saving.failure}</Alert>{/if}
  <div class="flex items-center gap-3">
    <p class="min-w-0 flex-1 text-13 text-muted">{t.yourMonth.onlyYou}</p>
    <Button class="h-11 px-4" onclick={save}>{t.yourMonth.download}</Button>
  </div>
</section>
