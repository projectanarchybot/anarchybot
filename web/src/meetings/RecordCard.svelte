<!-- The record of a meeting that ended: what it came to, what was decided and the tasks the person confirms. -->
<script lang="ts">
  import { SvelteMap } from 'svelte/reactivity'
  import { narrow, useApp } from '../lib/app.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import type { ConversationView, Held } from '../lib/conversation.svelte'
  import { list } from '../lib/format'
  import { writtenAt } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { MeetingPoint, MeetingQuestion } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import BotStack from '../ui/BotStack.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import Switch from '../ui/Switch.svelte'
  import { dueDay } from './words'

  type Props = { conversation: ConversationView; meeting: Held; open: boolean; ontoggle: () => void }
  let { conversation, meeting, open, ontoggle }: Props = $props()

  const app = useApp()
  const minutes = $derived(Math.max(1, Math.round((meeting.endedAt - meeting.startedAt) / 60_000)))
  const title = $derived(narrow.current ? t.meetings.recordShort(minutes) : t.meetings.record(meeting.title, minutes))
  const of = (kind: MeetingPoint['kind']) => meeting.points.filter((point) => point.kind === kind)
  const tasks = $derived(of('task'))
  const missed = $derived(meeting.bots.filter((bot) => bot.missed).map((bot) => app.agent(bot.agentId).name))

  /** A switch just turned, until the server says so. */
  const turned = new SvelteMap<string, boolean>()
  const kept = (point: MeetingPoint) => turned.get(point.id) ?? point.kept
  const chosen = $derived(tasks.filter((point) => !point.confirmed && kept(point)).length)
  let failure = $state<string>()

  function tell(question: MeetingQuestion) {
    failure = undefined
    app.ask(question).catch((error: unknown) => {
      failure = why(error)
      turned.clear()
    })
  }

  function keep(point: MeetingPoint, on: boolean) {
    turned.set(point.id, on)
    tell({ type: 'meetingKeep', id: meeting.id, point: point.id, kept: on })
  }

  const under = (point: MeetingPoint): string =>
    [point.agentId && app.agent(point.agentId).name, point.due && dueDay(point.due, roughNow()), point.confirmed && t.meetings.onBoard]
      .filter(Boolean)
      .join(', ')
</script>

{#snippet heading(text: string)}
  <h4 class="flex h-8 items-center text-16 font-semibold">{text}</h4>
{/snippet}

<section class="aside-card w-full gap-4! max-mid:gap-3!" aria-label={title}>
  <div class="flex items-center gap-3.5 max-mid:gap-3">
    <IconTile icon={more.phone} tone="violet" size={narrow.current ? 40 : 44} />
    <div class="min-w-0 flex-1">
      <h3 class="text-18 font-semibold max-mid:text-16">{title}</h3>
      <p class="text-13 text-muted">{writtenAt(meeting.startedAt, roughNow(), false)}</p>
    </div>
    {#if !narrow.current}<BotStack agents={app.agentsOf(meeting.bots.map((bot) => bot.agentId))} size={32} />{/if}
  </div>
  {#if meeting.summary}<p class="text-15 leading-[23px] [overflow-wrap:anywhere]">{meeting.summary}</p>{/if}
  {#if missed.length > 0}<p class="text-13 text-muted">{t.meetings.unanswered(list(missed))}</p>{/if}

  {#if of('decided').length > 0}
    <div>
      {@render heading(t.meetings.decided)}
      <ul>
        {#each of('decided') as point (point.id)}
          <li class="flex min-h-10 items-center gap-3">
            <Icon name="check" size={18} class="flex-none text-green-ink" />
            <span class="min-w-0 [overflow-wrap:anywhere]">{point.text}</span>
          </li>
        {/each}
      </ul>
    </div>
  {/if}

  {#if of('open').length > 0}
    <div>
      {@render heading(t.meetings.needsYou)}
      <ul class="flex flex-col gap-3">
        {#each of('open') as point (point.id)}
          <li class="flex flex-col gap-2">
            <span class="[overflow-wrap:anywhere]">{point.text}</span>
            {#if app.participates && point.options}
              <div class="flex flex-wrap gap-2.5">
                {#each point.options as option, at (at)}
                  <Button look={at === 0 ? 'strong' : 'outline'} class="h-12 px-4.5 max-mid:flex-1" onclick={() => app.send(conversation, `${point.text} ${option}`)}>{option}</Button>
                {/each}
              </div>
            {/if}
          </li>
        {/each}
      </ul>
    </div>
  {/if}

  {#if tasks.length > 0}
    <div>
      {@render heading(t.meetings.tasks)}
      <ul>
        {#each tasks as point (point.id)}
          <li class="flex min-h-13 items-center gap-3">
            {#if point.agentId}<Bot agent={app.agent(point.agentId)} size={narrow.current ? 32 : 36} />{/if}
            <span class="flex min-w-0 flex-1 flex-col">
              <span class="leading-[19px] font-medium [overflow-wrap:anywhere]">{point.text}</span>
              <span class="text-13 text-muted">{under(point)}</span>
            </span>
            {#if meeting.toBoard && app.participates && !point.confirmed}
              <Switch aria-label={point.text} bind:checked={() => kept(point), (on) => keep(point, on)} />
            {/if}
          </li>
        {/each}
      </ul>
    </div>
  {/if}

  {#if failure}<Alert>{failure}</Alert>{/if}
  <div class="flex flex-wrap gap-2.5 max-mid:flex-col">
    {#if meeting.toBoard && app.participates && chosen > 0}
      <Button look="strong" class="h-12 px-4.5" onclick={() => tell({ type: 'meetingConfirm', id: meeting.id })}>{t.meetings.put(chosen)}</Button>
    {/if}
    {#if meeting.firstMessage}
      <Button class="h-12 px-4.5 max-mid:h-11" aria-expanded={open} onclick={ontoggle}>{open ? t.call.hideSaid : t.call.seeSaid}</Button>
    {/if}
  </div>
</section>
