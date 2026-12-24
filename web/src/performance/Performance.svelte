<script lang="ts">
  import { choosable } from '../lib/agents'
  import { narrow, useApp } from '../lib/app.svelte'
  import { usd } from '../lib/format'
  import { latest } from '../lib/latest.svelte'
  import { workTime } from '../lib/page-format'
  import type { BotPerformance, Workspace } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import NoBot from '../ui/NoBot.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import Segments from '../ui/Segments.svelte'
  import AdviceCard from './AdviceCard.svelte'
  import Stat from './Stat.svelte'
  import { bars, isLate, percent, priceEach, totals, type Period } from './summary'

  /** Without a conversation, all the bots of the person. */
  type Props = { workspace: Workspace; conversationId?: string; period: Period }
  let { workspace, conversationId, period = $bindable() }: Props = $props()

  const app = useApp()
  const rev = $derived(workspace.itemsRev)
  const how = latest(() => {
    void rev
    const asked = { type: 'performance' as const, period, conversationId }
    return () => app.ask(asked)
  })
  const all = $derived(how.value && totals(how.value))
  const days = $derived(how.value ? bars(how.value, period) : [])
  const tallest = $derived(Math.max(1, ...days.map((day) => day.count)))

  const periods = $derived((['week', 'month'] as const).map((value) => ({ value, label: t.performance[value] })))
  const share = (bot: BotPerformance) => percent(bot.inTime, bot.withDay)
  const lit = (hundredths: number) => Array.from({ length: 10 }, (_, index) => index < Math.round(hundredths / 10))
  const took = (bot: BotPerformance) => (bot.millis === undefined ? t.performance.unknownShort : workTime(bot.millis))
  const cost = (bot: BotPerformance) => (bot.costUsd === undefined ? t.performance.unknownShort : usd(bot.costUsd, bot.estimated))
  const difference = (by: number) => {
    const month = period === 'month'
    return by > 0 ? t.performance.more(by, month) : by < 0 ? t.performance.fewer(-by, month) : t.performance.same(month)
  }
</script>

{#snippet face(bot: BotPerformance)}
  {const agent = $derived(app.agent(bot.agentId))}
  <Bot {agent} size={40} state={app.stateOf(bot.agentId)} />
  <span class="min-w-0">
    <span class="block truncate font-semibold">{agent.name}</span>
    <span class="block truncate text-13 text-muted">{agent.role}</span>
  </span>
{/snippet}

{#snippet onTime(bot: BotPerformance)}
  {const hundredths = $derived(share(bot))}
  {#if hundredths === undefined}
    <span class="text-13 text-muted">{t.performance.unknownShort}</span>
  {:else}
    <span class="flex items-center gap-2.5">
      <span class="w-22"><Segments lit={lit(hundredths)} tone={isLate(bot) ? 'bg-orange' : 'bg-green'} height="h-3.5" /></span>
      <span class="w-10 text-right text-13 font-medium tabular-nums">{hundredths}%</span>
    </span>
  {/if}
{/snippet}

<div class="flex flex-col gap-3.5">
  {#if how.failure}<Alert>{how.failure}</Alert>{/if}
  {#if app.participates && choosable(workspace.agents).length === 0}<NoBot />{/if}
  {#if how.value && all}
    <div class="grid grid-cols-2 gap-3.5 wide:grid-cols-4">
      <Stat label={t.performance.delivered} value={String(all.delivered)} note={difference(all.difference)} tone={all.difference > 0 ? 'green' : undefined} />
      <Stat
        label={t.performance.inTime}
        value={all.share === undefined ? t.performance.unknownShort : `${all.share}%`}
        note={all.share === undefined ? t.performance.noDay : t.performance.wereLate(all.late)}
      />
      <Stat
        label={t.performance.sentBack}
        value={String(all.redone)}
        note={all.redone > 0 && all.mostFrom ? t.performance.mostFrom(all.mostFrom.redone, app.agent(all.mostFrom.agentId).name) : undefined}
        tone="orange"
      />
      <Stat
        label={t.performance.spent}
        value={all.cost === undefined ? t.performance.unknownShort : usd(all.cost, all.estimated)}
        note={all.cost === undefined ? t.performance.unknown : all.delivered > 0 ? t.performance.each(priceEach(all.cost, all.delivered)) : undefined}
      />
    </div>

    <div class="flex flex-wrap items-start gap-3.5">
      <section class="min-w-0 flex-[999_1_560px] rounded-3xl border border-line bg-card p-4.5">
        <header class="flex items-center gap-2">
          <h2 class="flex-1 text-16 font-semibold">{t.performance.byBot}</h2>
          <Segmented label={t.performance.period} options={periods} bind:value={period} />
        </header>
        {#if narrow.current}
          <ul class="flex flex-col">
            {#each how.value.bots as bot (bot.agentId)}
              <li class="flex flex-col gap-2 border-t border-line py-3 first:border-t-0">
                <div class="flex items-center gap-3">{@render face(bot)}</div>
                <dl class="grid grid-cols-2 gap-x-3 gap-y-1 text-13">
                  <dt class="text-muted">{t.performance.done}</dt>
                  <dd class="text-right font-semibold tabular-nums">{bot.delivered}</dd>
                  <dt class="text-muted">{t.performance.inTime}</dt>
                  <dd class="flex justify-end">{@render onTime(bot)}</dd>
                  <dt class="text-muted">{t.performance.redone}</dt>
                  <dd class="text-right tabular-nums">{bot.redone}</dd>
                  <dt class="text-muted">{t.performance.time}</dt>
                  <dd class="text-right tabular-nums">{took(bot)}</dd>
                  <dt class="text-muted">{t.performance.cost}</dt>
                  <dd class="text-right tabular-nums">{cost(bot)}</dd>
                </dl>
              </li>
            {/each}
          </ul>
        {:else}
          <table class="w-full table-fixed">
            <thead class="text-13 text-muted">
              <tr class="h-7.5 text-right">
                <th class="px-1.5 text-left font-normal" scope="col">{t.performance.bot}</th>
                <th class="w-22 font-normal" scope="col">{t.performance.done}</th>
                <th class="w-41 font-normal" scope="col">{t.performance.inTime}</th>
                <th class="w-19 font-normal" scope="col">{t.performance.redone}</th>
                <th class="w-21 font-normal" scope="col">{t.performance.time}</th>
                <th class="w-23 pr-1.5 font-normal" scope="col">{t.performance.cost}</th>
              </tr>
            </thead>
            <tbody>
              {#each how.value.bots as bot (bot.agentId)}
                <tr class="h-16 text-right tabular-nums">
                  <th class="px-1.5 text-left font-normal" scope="row"><span class="flex items-center gap-3">{@render face(bot)}</span></th>
                  <td class="font-semibold">{bot.delivered}</td>
                  <td><span class="flex justify-end">{@render onTime(bot)}</span></td>
                  <td class={['font-medium', bot.redone === 0 && 'text-muted']}>{bot.redone}</td>
                  <td class="font-medium">{took(bot)}</td>
                  <td class="pr-1.5 font-medium">{cost(bot)}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        {/if}
        {#if all.delivered === 0}<p class="pt-2 text-13 text-muted">{t.performance.empty}</p>{/if}
      </section>

      <div class="flex w-85 flex-auto flex-col gap-3.5 mid:flex-none">
        <section class="flex flex-col gap-2 rounded-3xl border border-line bg-card p-4.5">
          <h2 class="flex min-h-8 items-center text-16 font-semibold">{t.performance.perDay}</h2>
          <ul class="flex items-end gap-1">
            {#each days as day (day.label)}
              <li class="flex h-37 min-w-0 flex-1 flex-col items-center justify-end gap-1.5">
                <span class="sr-only">{t.performance.dayCount(day.label, day.count)}</span>
                {#if day.count > 0}<span class="text-12 font-semibold tabular-nums" aria-hidden="true">{day.count}</span>{/if}
                <span
                  class={['w-6.5', day.count === 0 ? 'rounded-xs bg-line' : ['rounded-[7px]', day.now ? 'bg-blue' : 'bg-outline']]}
                  style:height="{day.count === 0 ? 4 : Math.round((day.count / tallest) * 98)}px"
                ></span>
                <span class="text-12 text-muted" aria-hidden="true">{day.label}</span>
              </li>
            {/each}
          </ul>
        </section>
        {#if how.value.advice}<AdviceCard advice={how.value.advice} />{/if}
      </div>
    </div>
  {/if}
</div>
