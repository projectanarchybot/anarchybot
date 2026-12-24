<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { monthSaid, weekdayName } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { ArrivedForm } from '../lib/protocol'
  import Bot from '../ui/Bot.svelte'

  /** `running`: the flow it began is still at work. */
  type Props = { form: ArrivedForm; at: number; running: boolean }
  let { form, at, running }: Props = $props()

  /** For how long it is said to have arrived just now. */
  const RECENT = 10 * 60_000
  /** Past this an answer goes under its question. */
  const SHORT = 40

  const app = useApp()
  const bot = $derived(app.agent(form.agentId))
  // Looked at once: a card does not move by itself.
  const recent = $derived(Date.now() - at < RECENT)
  // Pictures are under the card, as files are.
  const rows = $derived(form.answers.filter((one) => one.kind !== 'picture' && one.value !== form.from))

  /** A day is written `YYYY-MM-DD`, and said as people say it. */
  function onDay(value: string): string {
    const [year, month, day] = value.split('-').map(Number)
    const date = new Date(year!, month! - 1, day!)
    const arrived = new Date(at)
    const near = date.getFullYear() === arrived.getFullYear() && date.getMonth() === arrived.getMonth()
    return t.flowForm.onDay(weekdayName(date.getTime()), date.getDate(), monthSaid(date.getTime(), at), near)
  }
</script>

<div class="flex w-full max-w-105 flex-col gap-3.5 rounded-3xl surface p-5">
  <div class="flex items-center gap-3">
    <Bot agent={bot} size={44} state={running ? 'working' : undefined} />
    <div class="flex min-w-0 flex-col">
      <h3 class="text-16 leading-5.5 font-semibold [overflow-wrap:anywhere]">{form.from === undefined ? form.title : t.flowForm.from(form.title, form.from)}</h3>
      <p class="text-13 leading-4.5 text-muted">{recent ? t.flowForm.arrivedNow : t.flowForm.arrived}</p>
    </div>
  </div>
  {#if rows.length > 0}
    <dl class="flex flex-col gap-2 rounded-[18px] bg-field p-3.5">
      {#each rows as answer, index (index)}
        {const long = $derived(answer.value.length > SHORT || answer.value.includes('\n'))}
        <div class={['flex gap-x-3', long ? 'flex-col' : 'items-baseline']}>
          <dt class="min-w-0 flex-1 text-13 text-muted [overflow-wrap:anywhere]">{answer.label}</dt>
          <dd class={['font-medium whitespace-pre-wrap [overflow-wrap:anywhere]', !long && 'text-right']}>{answer.kind === 'day' ? onDay(answer.value) : answer.value}</dd>
        </div>
      {/each}
    </dl>
  {/if}
  <p class="text-13 leading-4.75 text-muted">{running ? `${t.flowForm.began(bot.name)} ` : ''}{t.flowForm.read}</p>
</div>
