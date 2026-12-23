<!-- Where the meeting of a group is marked: what is talked about, when, and who takes part. -->
<script module lang="ts">
  import { lazy } from '../lib/lazy'

  // Only where a meeting can be held by voice.
  const session = lazy(() => import('../calls/session.svelte'))
</script>

<script lang="ts">
  import { tick, untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { capitalized } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { Agent, Every, Meeting, MeetingEdit } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import { conversationHref } from '../lib/route'
  import { dayName } from '../routines/words'
  import { dragged } from '../folders/drag'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'
  import Segmented from '../ui/Segmented.svelte'
  import Select from '../ui/Select.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import TopicDialog from './TopicDialog.svelte'

  type Props = { conversation: ConversationView }
  let { conversation }: Props = $props()

  const app = useApp()
  const rows = dragged('application/x-anarchy-topic')
  const EVERY: Every[] = ['once', 'week', 'day']
  const LIMITS = [6, 10, 15, 20, 30, 40]
  const MOST_TOPICS = 20

  const planned = $derived(conversation.planned)
  let failure = $state<string>()

  // The meeting is marked when the page is first opened. One that goes on is followed in the conversation.
  $effect(() => {
    if (conversation.going) return location.replace(conversationHref(conversation.id))
    if (planned || !app.participates) return
    const conversationId = conversation.id
    const zone = Intl.DateTimeFormat().resolvedOptions().timeZone
    untrack(() => tell(() => app.ask({ type: 'meetingPlan', conversationId, zone })))
  })

  const editOf = ({ bots, topics, toBoard, every, weekday, at, turnLimit }: Meeting): MeetingEdit => ({
    bots: bots.map((bot) => bot.agentId),
    topics: topics.map(({ id, title, agentId, minutes }) => ({ id, title, agentId, minutes })),
    toBoard,
    every,
    weekday,
    at,
    turnLimit,
  })

  /** What is on screen: what the person changed, until the server says how it stands. */
  let edit = $derived(planned && editOf(planned))

  function tell(work: () => Promise<unknown>) {
    failure = undefined
    work().catch((error: unknown) => {
      failure = why(error)
      edit = planned && editOf(planned)
    })
  }

  function change(patch: Partial<MeetingEdit>) {
    if (!planned || !edit) return
    const { id } = planned
    const next = { ...edit, ...patch }
    edit = next
    tell(() => app.ask({ type: 'meetingSave', id, edit: next }))
  }

  /** The bots of the group, the one that conducts first. */
  const members = $derived(
    app
      .agentsOf(conversation.agentIds)
      .filter((agent) => !agent.removed)
      .toSorted((a, b) => Number(b.id === planned?.chair) - Number(a.id === planned?.chair)),
  )
  const seated = $derived(members.filter((agent) => edit?.bots.includes(agent.id)))
  const chair = $derived(members.find((agent) => agent.id === planned?.chair))

  const nameOf = (agent: Agent): string =>
    agent.id === planned?.chair
      ? t.meetings.conducts(agent.name)
      : agent.role
        ? t.meetings.named(agent.name, agent.role.toLocaleLowerCase(t.language))
        : agent.name

  function about(agent: Agent): string {
    if (!edit?.bots.includes(agent.id)) return t.meetings.out
    if (agent.id === planned?.chair && planned.previous) return t.meetings.lastTime
    return planned?.bots.find((bot) => bot.agentId === agent.id)?.task ?? t.meetings.prepares
  }

  const sit = (agentId: string, on: boolean) =>
    edit && change({ bots: on ? [...edit.bots, agentId] : edit.bots.filter((id) => id !== agentId) })

  /** The line being changed, or one past the last for a new one. */
  let opened = $state<number>()

  function move(from: number, to: number) {
    if (!edit || from === to || to < 0 || to >= edit.topics.length) return
    const topics = [...edit.topics]
    topics.splice(to, 0, ...topics.splice(from, 1))
    change({ topics })
  }

  function keys(event: KeyboardEvent & { currentTarget: HTMLButtonElement }, at: number) {
    const by = event.key === 'ArrowUp' ? -1 : event.key === 'ArrowDown' ? 1 : 0
    if (by === 0) return
    event.preventDefault()
    const grip = event.currentTarget
    move(at, at + by)
    // A line that changes place loses the focus.
    void tick().then(() => grip.focus())
  }

  /** By voice where calls can be made, in writing otherwise. */
  function begin() {
    if (!planned) return
    const { id, chair } = planned
    const conversationId = conversation.id
    tell(async () => {
      if (app.workspace?.calls) return (await session()).startCall(app, conversationId, chair)
      await app.ask({ type: 'meetingStart', id })
      location.hash = conversationHref(conversationId)
    })
  }
</script>

{#snippet title(text: string)}
  <h2 class="flex h-8 flex-none items-center text-16 font-semibold">{text}</h2>
{/snippet}

<main class="flex min-h-0 min-w-0 flex-1 flex-col max-mid:h-full mid:overflow-hidden mid:rounded-[24px] mid:surface">
  <header class="flex flex-none items-center gap-3 px-6 pt-5 pb-2 max-mid:px-3 max-mid:pt-2">
    <IconButton icon={more.arrowLeft} label={t.back} size={44} iconSize={20} href={conversationHref(conversation.id)} />
    <h1 class="min-w-0 flex-1 truncate text-18 font-semibold">{planned?.title}</h1>
    {#if app.participates && planned}
      <!-- On a phone the icon alone leaves room for the name of the meeting. -->
      <Button look="strong" class="flex h-11 items-center justify-center gap-2 px-4.5 max-mid:w-11 max-mid:px-0" onclick={begin}>
        <Icon name={more.phone} size={16} /><span class="max-mid:sr-only">{t.meetings.begin}</span>
      </Button>
    {/if}
  </header>
  {#if failure}<div class="px-7 max-mid:px-4"><Alert>{failure}</Alert></div>{/if}

  <div class="@container min-h-0 flex-1 overflow-y-auto px-7 py-4 max-mid:px-4">
    {#if planned && edit}
      <div class="grid grid-cols-1 items-start gap-5 @min-[760px]:grid-cols-2">
        <div class="flex min-w-0 flex-col gap-4">
          <section class="card gap-1!">
            {@render title(t.meetings.agenda)}
            <p class="text-13 text-muted">
              {chair ? t.meetings.built(chair.name) : ''}
              {t.meetings.cost(planned.requests)}
            </p>
            <ol>
              {#each edit.topics as topic, at (topic.id ?? topic)}
                <li class="flex min-h-14 items-center gap-3 rounded-2xl data-dropping:bg-blue-soft" {@attach rows.takes((from) => move(Number(from), at))}>
                  <button
                    type="button"
                    class="flex h-11 w-5 flex-none cursor-grab items-center justify-center text-outline"
                    draggable={app.participates}
                    disabled={!app.participates}
                    aria-label={t.meetings.reorder(topic.title)}
                    ondragstart={(event) => rows.carry(event, String(at))}
                    onkeydown={(event) => keys(event, at)}
                  >
                    <Icon name="menu" size={18} />
                  </button>
                  <button type="button" class="flex min-h-11 min-w-0 flex-1 items-center gap-3 text-left" disabled={!app.participates} onclick={() => (opened = at)}>
                    <span class="font-semibold text-muted tabular-nums">{at + 1}</span>
                    <span class="min-w-0 flex-1 truncate font-medium">{topic.title}</span>
                    {#if topic.agentId}
                      {const owner = $derived(app.agent(topic.agentId!))}
                      <Bot agent={owner} size={28} />
                      <span class="sr-only">{owner.name}</span>
                    {/if}
                    <span class="flex-none text-13 text-muted tabular-nums">{t.meetings.short(topic.minutes)}</span>
                  </button>
                </li>
              {/each}
            </ol>
            {#if app.participates && edit.topics.length < MOST_TOPICS}
              <button type="button" class="flex h-12 w-full items-center gap-2.5 rounded-[14px] bg-field px-3.5 text-left text-muted" onclick={() => (opened = edit!.topics.length)}>
                <Icon name="plus" size={18} />{t.meetings.addTopic}
              </button>
            {/if}
          </section>

          <section class="card gap-3!">
            {@render title(t.meetings.when)}
            <Segmented
              label={t.meetings.when}
              fill
              options={EVERY.map((value) => ({ value, label: t.meetings.every[value] }))}
              bind:value={() => edit!.every, (every) => change({ every, at: edit!.at || (every === 'once' ? '' : '09:00') })}
            />
            <div class="flex gap-2.5">
              {#if edit.every === 'week'}
                <Select class="flex-1 [&_select]:w-full" aria-label={t.meetings.weekday} value={String(edit.weekday)} onchoose={(day) => change({ weekday: Number(day) })}>
                  {#each [1, 2, 3, 4, 5, 6, 7] as day (day)}
                    <option value={String(day)}>{capitalized(dayName(day))}</option>
                  {/each}
                </Select>
              {/if}
              <input
                type="time"
                class="control h-12 min-w-0 flex-1 tabular-nums"
                aria-label={t.meetings.hour}
                disabled={!app.participates}
                value={edit.at && edit.at.padStart(5, '0')}
                onchange={(event) => change({ at: event.currentTarget.value })}
              />
            </div>
            <!-- What runs with nobody there has an end set by the person. -->
            {#if edit.every !== 'once' || edit.at !== ''}
              <label class="flex items-center justify-between gap-3">
                <span class="text-13 text-muted">{t.meetings.limit}</span>
                <Select look="chip" value={String(edit.turnLimit ?? '')} onchoose={(limit) => change({ turnLimit: limit === '' ? undefined : Number(limit) })}>
                  <option value="">{t.meetings.usual}</option>
                  {#each LIMITS as limit (limit)}
                    <option value={String(limit)}>{t.meetings.speeches(limit)}</option>
                  {/each}
                </Select>
              </label>
            {/if}
          </section>
        </div>

        <div class="flex min-w-0 flex-col gap-4">
          <section class="card gap-0.5!">
            {@render title(t.meetings.who)}
            <div class="flex flex-col gap-1.5">
              {#each members as agent (agent.id)}
                {#snippet face()}<Bot {agent} size={44} />{/snippet}
                <SwitchLine
                  lead={face}
                  roomy
                  name={nameOf(agent)}
                  help={about(agent)}
                  disabled={!app.participates || agent.id === planned.chair}
                  get={() => edit!.bots.includes(agent.id)}
                  set={(on) => sit(agent.id, on)}
                />
              {/each}
            </div>
          </section>

          <section class="card gap-1.5!">
            {@render title(t.meetings.after)}
            <SwitchLine
              name={t.meetings.toBoard}
              help={t.meetings.onlyConfirmed}
              largerHelp
              disabled={!app.participates}
              get={() => edit!.toBoard}
              set={(toBoard) => change({ toBoard })}
            />
          </section>
        </div>
      </div>
    {/if}
  </div>
</main>

{#if opened !== undefined && edit}
  {const at = $derived(opened!)}
  {const topic = $derived(edit!.topics[at])}
  <TopicDialog
    {topic}
    bots={seated}
    onsave={(saved) => {
      change({ topics: topic ? edit!.topics.toSpliced(at, 1, saved) : [...edit!.topics, saved] })
      opened = undefined
    }}
    onremove={topic && edit.topics.length > 1
      ? () => {
          change({ topics: edit!.topics.toSpliced(at, 1) })
          opened = undefined
        }
      : undefined}
    onup={topic && at > 0
      ? () => {
          move(at, at - 1)
          opened = at - 1
        }
      : undefined}
    ondown={topic && at < edit.topics.length - 1
      ? () => {
          move(at, at + 1)
          opened = at + 1
        }
      : undefined}
    onclose={() => (opened = undefined)}
  />
{/if}
