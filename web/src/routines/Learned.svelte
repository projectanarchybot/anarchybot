<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { now } from '../lib/clock.svelte'
  import { daysBetween, timeOfDay, usd } from '../lib/format'
  import { t } from '../lib/page-texts'
  import type { Routine, Routines } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import DoneMark from '../ui/DoneMark.svelte'
  import { RecipeAnswer } from './answerRecipe.svelte'
  import LearnedBox from './LearnedBox.svelte'
  import { longDay, moment } from './words'

  /** Equal results that let a routine do without its bot, as the server counts them. */
  const TO_LEARN = 3

  type Props = { routine: Routine; onchange: (routines: Routines) => void }
  let { routine, onchange }: Props = $props()

  const app = useApp()
  // svelte-ignore state_referenced_locally
  const answer = new RecipeAnswer(app, onchange)
  const words = t.routinesPage.learned
  const learned = $derived(routine.learned)
  const agent = $derived(app.agent(routine.agentId))
  const month = $derived.by(() => {
    const day = new Date(now())
    return `${day.getFullYear()}-${String(day.getMonth() + 1).padStart(2, '0')}`
  })
  const saved = $derived((learned?.month === month ? learned.monthFree : 0) * (learned?.costUsd ?? 0))
  const upcoming = $derived(routine.on ? routine.next : undefined)
</script>

{#if answer.failure}<Alert>{answer.failure}</Alert>{/if}
{#if learned?.state === 'trial'}
  <LearnedBox {agent} state="working" label={words.learningTitle} title={words.learningTitle} note={words.learning(TO_LEARN - learned.checks.length, agent.name)}>
    <ul class="flex flex-col gap-2.5">
      {#each learned.checks as check (check.at)}
        <li class="flex h-13 items-center gap-2.5 rounded-2xl bg-field px-3">
          <DoneMark size={22} />
          <span class="flex flex-col"><span class="font-medium">{moment(check.at, now())}</span><span class="text-13 text-muted">{words.same}</span></span>
        </li>
      {/each}
      {#if upcoming !== undefined}
        <li class="flex h-13 items-center gap-2.5 rounded-2xl bg-field px-3">
          <span class="size-5.5 flex-none rounded-full border-2 border-muted" aria-hidden="true"></span>
          <span class="flex flex-col">
            <span class="font-medium">{daysBetween(upcoming, now()) === 0 ? words.next(timeOfDay(upcoming)) : moment(upcoming, now())}</span>
            <span class="text-13 text-muted">{words.willCompare}</span>
          </span>
        </li>
      {/if}
    </ul>
  </LearnedBox>
{:else if learned?.state === 'active'}
  <LearnedBox {agent} state="done" label={words.activeTitle} title={words.activeTitle} note={words.onlyCalls(agent.name)}>
    <dl class="flex flex-col gap-2.5 rounded-[18px] bg-field p-3.5">
      {#each [[words.free, String(learned.free), ''], [words.called(agent.name), String(learned.called), ''], ...(learned.costUsd ? [[words.saved, usd(saved), 'text-green-ink']] : []), ...(learned.checkAt ? [[words.checkAgain, longDay(learned.checkAt), '']] : [])] as [label, value, tone] (label)}
        <div class="flex items-center gap-2">
          <dt class="flex-1 text-13 text-muted">{label}</dt>
          <dd class={['font-medium tabular-nums', tone]}>{value}</dd>
        </div>
      {/each}
    </dl>
    <p class="text-13 leading-[19px] text-muted">{words.onlyReads(agent.name)}</p>
    {#if app.participates}<Button class="h-11 w-full" onclick={() => answer.say(routine.id, false)}>{words.back(agent.name)}</Button>{/if}
  </LearnedBox>
{:else if learned?.state === 'left'}
  {const title = $derived(learned.page ? words.siteChanged : words.changed)}
  <LearnedBox {agent} state="waiting" label={title} {title} note={words.learnsAgain(agent.name)} />
{/if}
