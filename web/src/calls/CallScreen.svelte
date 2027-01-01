<script module lang="ts">
  import { lazy } from '../lib/lazy'

  // Only in the call of a group, which is its meeting.
  const round = lazy(() => import('../meetings/Round.svelte'))
  const side = lazy(() => import('../meetings/Side.svelte'))
  const openPoint = lazy(() => import('../meetings/OpenPoint.svelte'))
  const site = lazy(() => import('./Site.svelte'))
  const holdButton = lazy(() => import('./Hold.svelte'))
  const bringDialog = lazy(() => import('./BringDialog.svelte'))
</script>

<script lang="ts">
  import { untrack } from 'svelte'
  import { MediaQuery } from 'svelte/reactivity'
  import { choosable } from '../lib/agents'
  import { narrow, touch, useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { stopwatch } from '../lib/format'
  import { t } from '../lib/page-texts'
  import { conversationHref } from '../lib/route'
  import { minutesLeft, placeOf } from '../meetings/words'
  import ApprovalCard from '../conversation/ApprovalCard.svelte'
  import Composer from '../conversation/Composer.svelte'
  import { describe, doing } from '../conversation/describe'
  import Alert from '../ui/Alert.svelte'
  import OpenSafely from '../voice/OpenSafely.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import type { IconSource } from '../ui/icons'
  import { parse } from '../lib/markdown-blocks'
  import Markdown from '../ui/Markdown.svelte'
  import { more } from '../ui/moreIcons'
  import Pill from '../ui/Pill.svelte'
  import RowMenu from '../ui/RowMenu.svelte'
  import Control from './Control.svelte'
  import Face from './Face.svelte'
  import type { CallSession } from './session.svelte'

  type Props = { conversation: ConversationView; call: CallSession }
  let { conversation, call }: Props = $props()

  /** A phone that is not as tall as the drawing's. */
  const short = new MediaQuery('(max-height: 820px)')
  const app = useApp()
  // A call of a group is the same call, where who speaks changes. The meeting is kept after it
  // ends, while what closes it is still being said.
  let sitting = $state(untrack(() => (conversation.going ?? conversation.planned)?.id))
  $effect.pre(() => {
    if (conversation.going) sitting = conversation.going.id
  })
  const meeting = $derived(conversation.meetings.find((one) => one.id === sitting))
  /** Who of a meeting spoke last, kept between one turn and the next. */
  let spoke = $state<string>()
  $effect.pre(() => {
    if (meeting?.speaker) spoke = meeting.speaker
  })
  const speaker = $derived(meeting ? (spoke ?? meeting.chair) : (call.speaker ?? call.agentId))
  const host = $derived(meeting ? app.agent(speaker) : app.agent(call.agentId))
  /** With others brought in, who is not speaking stands smaller beside who is. */
  const beside = $derived(
    call.guests.length === 0 ? [] : [call.agentId, ...call.guests.map((one) => one.agentId)].filter((id) => id !== speaker),
  )
  const bringable = $derived(
    meeting || !app.participates
      ? []
      : choosable(app.workspace?.agents ?? []).filter(
          (one) => one.id !== call.agentId && !call.guests.some((guest) => guest.agentId === one.id),
        ),
  )
  let bringing = $state(false)
  const agent = $derived(app.agent(speaker))
  const asks = $derived(meeting?.asking ? meeting.points.findLast((point) => point.kind === 'open') : undefined)
  /** On a phone the agenda takes the place of who speaks. */
  let seeing = $state(false)
  const agenda = $derived(narrow.current && seeing ? meeting : undefined)
  const back = $derived(conversationHref(conversation.id))
  let writing = $state(false)
  let field = $state<HTMLTextAreaElement>()
  let body = $state<HTMLDivElement>()
  /** Said once it stops, and only where there was one. */
  let recorded = $state(false)
  $effect(() => {
    if (call.recording !== undefined) recorded = true
  })

  const shown = $derived(parse(call.shown))
  /** Who else is at work while these two talk. */
  const others = $derived(
    conversation.activities.filter((one) => one.state === 'working' && one.agentId !== speaker),
  )
  const answering = $derived(conversation.activities.some((one) => one.agentId === speaker && one.state === 'working'))
  /** Read again each time the call counts a second. */
  const now = $derived(call.time >= 0 ? Date.now() : 0)

  /** A phone shows what its camera sees, a computer its screen, where the browser can. */
  const shows = $derived(
    touch.current ? 'camera' : 'getDisplayMedia' in (navigator.mediaDevices ?? {}) ? 'screen' : undefined,
  )
  /** A bot run by another tool, or by a model of another service, may not see pictures. */
  const seen = $derived(
    (meeting ? conversation.agentIds : [call.agentId]).some((id) => {
      const one = app.agent(id)
      return one.engine !== 'acp' && !one.model.startsWith('@')
    }),
  )

  function pass() {
    if (meeting) void app.ask({ type: 'meetingPass', id: meeting.id })
  }

  /** A meeting going on is ended with its record, and the call ends once that is said. */
  function finish() {
    if (meeting?.state === 'going') void app.ask({ type: 'meetingEnd', id: meeting.id })
    else call.hangUp()
  }

  const asked = $derived(conversation.messages.findLast((message) => message.approval))
  /** Kept on screen after the answer, until it has shown it. */
  let answered = $state<string>()
  $effect(() => {
    const approval = asked?.approval
    if (approval && !approval.answer && answered !== approval.id) {
      answered = approval.id
      call.cardShown(approval.id)
    }
  })

  const options = $derived([
    { name: t.call.record, checked: call.recording !== undefined, chosen: () => call.record(call.recording === undefined) },
    { name: t.call.hold, checked: call.hold, chosen: () => call.holdToTalk(!call.hold) },
    ...(call.sited && !call.watching ? [{ name: t.call.seeSite, chosen: () => (call.watching = true) }] : []),
  ])

  /** What was pressed goes from the screen with this: the keyboard stays in the call. */
  function stopRecording() {
    call.record(false)
    body?.focus()
  }

  function closeSite() {
    call.watching = false
    body?.focus()
  }

  /** Where the space bar already means something: a field, or a button other than the one to hold. */
  const TAKES_SPACE = 'input, textarea, select, a[href], [contenteditable], button:not([data-hold])'

  function keys(event: KeyboardEvent) {
    if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey) return
    if (event.key === 'Escape') location.hash = back
    else if (call.hold && event.code === 'Space') {
      if (event.target instanceof Element && event.target.closest(TAKES_SPACE)) return
      event.preventDefault()
      if (!event.repeat) call.press()
    } else if (event.key.toLowerCase() === 'm' && !call.hold && !(event.target instanceof HTMLTextAreaElement)) call.mute()
  }

  // Leaving the screen lets go of what is held.
  $effect(() => () => call.release())
</script>

<svelte:window
  onkeydown={keys}
  onkeyup={(event) => {
    if (event.code !== 'Space' || !call.holding) return
    event.preventDefault()
    call.release()
  }}
  onblur={() => call.release()}
/>
<svelte:document onvisibilitychange={() => document.hidden && call.release()} />

{#snippet warning(icon: IconSource, title: string, detail: string, action: string, press: () => void)}
  <div class="flex h-15 w-full max-w-105 items-center gap-2.5 rounded-[30px] border-[1.5px] border-orange bg-panel pr-2 pl-4">
    <span class="text-orange-ink"><Icon name={icon} size={20} /></span>
    <p class="min-w-0 flex-1">
      <span class="block truncate font-semibold">{title}</span>
      <span class="block truncate text-13 text-muted">{detail}</span>
    </p>
    <Button look="strong" class="h-11 px-4.5" onclick={press}>{action}</Button>
  </div>
{/snippet}

{#snippet cards()}
  {#if others.length > 0}
    <section class="card flex-none" aria-label={t.call.meanwhile}>
      <!-- A phone has room for one line of each. -->
      {#if !narrow.current}<h2 class="flex h-8 items-center text-16 font-semibold">{t.call.meanwhile}</h2>{/if}
      {#each others as activity (activity.agentId)}
        {const other = $derived(app.agent(activity.agentId))}
        <div class="flex items-center gap-3">
          <Bot agent={other} size={40} state="working" />
          <p class="min-w-0 flex-1">
            {#if narrow.current}
              <span class="flex gap-3 text-13">
                <span class="min-w-0 flex-1 truncate">{describe(activity, (id) => app.agent(id)).title}</span>
                {#if activity.state === 'working'}
                  <span class="text-green-ink tabular-nums">{stopwatch(Math.max(0, now - activity.since))}</span>
                {/if}
              </span>
            {:else}
              <span class="block truncate font-semibold">{other.name}</span>
              <span class="block truncate text-13 text-green-ink">
                {activity.state === 'working' && activity.step ? doing(activity.step) : other.role}
              </span>
            {/if}
          </p>
        </div>
      {/each}
    </section>
  {/if}
  {#if call.shown}
    <section class="card flex-none" aria-label={t.call.onScreen}>
      <h2 class="flex h-8 items-center text-16 font-semibold">{t.call.onScreen}</h2>
      <div class="min-w-0 overflow-x-auto"><Markdown blocks={shown} /></div>
    </section>
  {/if}
  <!-- On a phone what was said takes the place of the answer, until there is one. -->
  {#if call.said && !narrow.current}
    <section class="card flex-none" aria-label={t.call.said}>
      <h2 class="flex h-8 items-center text-16 font-semibold">{t.call.said}</h2>
      <p class="leading-[21px] text-muted [overflow-wrap:anywhere]">{call.said}</p>
    </section>
  {/if}
{/snippet}

<div class="flex h-full min-w-0 flex-1 gap-3">
  <main class="flex min-h-0 min-w-0 flex-1 flex-col mid:overflow-hidden mid:rounded-[24px] mid:surface">
    <h1 class="sr-only">{meeting?.title ?? t.call.title(host.name)}</h1>
    <header class="flex h-15 flex-none items-center gap-2 px-3 mid:h-[72px] mid:px-6">
      {#if narrow.current}
        <IconButton icon="chevronDown" label={t.call.minimize} size={44} iconSize={22} href={back} />
      {/if}
      <div class="min-w-0 flex-1 max-mid:text-center">
        <p class="truncate text-18 font-semibold max-mid:text-16">{agenda ? t.meetings.agenda : (meeting?.title ?? host.name)}</p>
        <p class="truncate text-13 text-muted">
          {#if agenda}{t.meetings.left(minutesLeft(agenda))}{:else if narrow.current}{meeting ? placeOf(meeting) : stopwatch(call.time)}{:else}{conversation.title}{/if}
        </p>
      </div>
      {#if narrow.current && !call.problem}
        <RowMenu label={t.call.options} size={44} items={options} />
      {/if}
      {#if narrow.current && meeting}
        <IconButton icon="menu" label={t.meetings.seeAgenda} size={44} pressed={seeing} onclick={() => (seeing = !seeing)} />
      {:else if !narrow.current}
        <p class="px-2 text-18 font-medium text-muted tabular-nums">{stopwatch(call.time)}</p>
        {#if !call.problem}<RowMenu label={t.call.options} size={44} items={options} />{/if}
        <IconButton icon={more.shrink} label={t.call.minimize} look="outline" size={44} href={back} />
      {/if}
    </header>

    <!-- svelte-ignore a11y_no_noninteractive_tabindex (reachable by keyboard so it can be scrolled) -->
    <div bind:this={body} class="flex min-h-0 flex-1 flex-col items-center gap-5 overflow-y-auto px-7" role="region" aria-label={t.call.title(host.name)} tabindex="0">
      {#if agenda}
        <div class="-mx-3 flex w-[calc(100%+24px)] flex-col gap-3 pb-3">
          {#await side() then { default: Side }}<Side meeting={agenda!} controls={false} headed={false} />{/await}
        </div>
      {/if}
      <div class={['my-auto w-full flex-col items-center gap-5 py-3', agenda ? 'hidden' : 'flex']}>
        {#if call.watching}
          {#await site() then { default: Site }}
            <Site conversationId={conversation.id} {agent} onclose={closeSite} />
          {/await}
        {:else}
          <!-- On a phone the face gives up the room the button to hold takes. -->
          {const width = $derived(narrow.current && call.hold ? (short.current ? 140 : 200) : meeting || beside.length > 0 ? (narrow.current ? 220 : 290) : undefined)}
          <div class="flex max-w-full items-center justify-center gap-2">
            <Face {agent} {call} {width} />
            {#each beside as id (id)}
              <span class="flex-none"><Bot agent={app.agent(id)} size={narrow.current ? 56 : 72} state="listening" /></span>
            {/each}
          </div>
        {/if}
        {#if beside.length > 0}<p class="text-14 font-semibold">{agent.name}</p>{/if}
        {#if meeting}
          <p class="text-14 text-muted">{agent.role ? t.meetings.named(agent.name, agent.role.toLocaleLowerCase(t.language)) : agent.name}</p>
        {/if}
        {#if call.problem}
          <div class="flex max-w-105 flex-col items-center gap-3">
            <Alert>{call.problem}</Alert>
            <OpenSafely />
            <Button onclick={() => call.hangUp()}>{t.back}</Button>
          </div>
        {:else}
          <!-- The face says the rest. -->
          {#if call.state === 'calling' || call.state === 'onHold'}
            <p class="text-13 font-medium text-muted" aria-hidden="true">{t.call.states[call.state]}</p>
          {/if}
          <!-- What only the person can settle takes the place of what is being said. -->
          {#if asks}
            <div class="w-full max-w-150">
              {#await openPoint() then { default: OpenPoint }}<OpenPoint {conversation} point={asks!} centered />{/await}
            </div>
          {:else}
            <!-- Read by the eyes only: the voice is saying it. -->
            <div class="w-full max-w-150 text-center text-[24px] leading-[34px] font-medium max-mid:text-20 max-mid:leading-7" aria-hidden="true">
              {#if call.current}
                <p>{call.current.text}</p>
              {:else if narrow.current}
                <p>{call.said}</p>
              {/if}
              {#if call.next}<p class="text-muted">{call.next.text}</p>{/if}
            </div>
          {/if}
          {#if call.endingSoon !== undefined}<p class="text-13 text-muted">{t.call.endingSoon(call.endingSoon)}</p>{/if}
          {#if call.fellBack}<p class="text-13 text-muted" role="status">{t.voice.fellBack}</p>{/if}
        {/if}
      </div>
      {#if call.guests.length > 0}
        <ul class="flex w-full max-w-105 flex-none flex-col gap-2 border-t border-line py-3">
          {#each call.guests as guest (guest.agentId)}
            {const who = $derived(app.agent(guest.agentId))}
            <li class="flex items-center gap-3">
              <Bot agent={who} size={36} />
              <p class="min-w-0 flex-1">
                <span class="block truncate text-14 font-semibold">{t.call.joined(who.name)}</span>
                <span class="block truncate text-13 text-muted tabular-nums">{t.call.since(stopwatch(guest.heardFrom))}</span>
              </p>
              <Button class="h-11 px-4.5" aria-label="{t.call.remove} {who.name}" onclick={() => call.dismiss(guest.agentId)}>{t.call.remove}</Button>
            </li>
          {/each}
        </ul>
      {/if}
      {#if narrow.current && !meeting}
        <div class="flex w-full flex-col gap-3 pb-3">{@render cards()}</div>
      {/if}
    </div>

    <!-- What changes without being asked for, said once, and never over the voice of the bot. -->
    <p class="sr-only" role="status">
      {call.unheard ? t.call.noSound : call.endingSoon !== undefined ? t.call.endingSoon(call.endingSoon) : call.state === 'speaking' || call.state === 'listening' ? '' : t.call.states[call.state]}
    </p>

    <p class="sr-only" role="status">{call.recording !== undefined ? t.call.recordingOn : recorded ? t.call.recordingOff : ''}</p>

    <footer class="mx-auto flex w-full max-w-180 flex-none flex-col items-center gap-3 px-3 pb-7 mid:pb-6">
      {#if asked?.approval && answered === asked.approval.id && app.participates}
        <div class="w-full">
          {#key asked.approval.id}
            <ApprovalCard approval={asked.approval} agent={app.agent(asked.agentId ?? speaker)} onleave={() => (answered = undefined)} />
          {/key}
        </div>
      {/if}
      {#if call.showing}
        {const { kind, stream } = $derived(call.showing!)}
        <div class="card w-full max-w-105 flex-row items-center gap-3">
          <video
            class="h-20 w-28 flex-none rounded-xl bg-pill-field object-cover"
            aria-label={t.call.showingPreview}
            autoplay
            muted
            playsinline
            {@attach (video) => void (video.srcObject = stream)}
          ></video>
          <p class="min-w-0 flex-1">
            <span class="block font-semibold">{kind === 'screen' ? t.call.showingScreen : t.call.showingCamera}</span>
            <span class="block text-13 text-muted">{t.call.seeing(agent.name)}</span>
          </p>
          <Button look="strong" class="h-11 px-4.5" onclick={() => call.show(kind)}>{t.call.stopShowing}</Button>
        </div>
      {/if}
      {#if call.unseen}
        {@render warning(more.camera, t.call.noCamera, t.call.allowCamera, t.call.ok, () => (call.unseen = false))}
      {/if}
      {#if call.notRecorded}
        {@render warning('mic', t.call.notRecorded, t.call.recordAgain, t.call.ok, () => (call.notRecorded = false))}
      {/if}
      {#if !call.hold && call.muted && call.unheard}
        {@render warning(more.micOff, t.call.noSound, t.call.notHeard(agent.name), t.call.unmute, () => call.mute())}
      {/if}
      {#if writing}
        <div class="w-full">
          <Composer
            {conversation}
            bind:field
            onsend={(text) => app.send(conversation, text, answering && !meeting ? speaker : undefined)}
          />
        </div>
      {/if}
      {#if meeting && !call.problem && !agenda}
        {#await round() then { default: Round }}<Round {conversation} {meeting} {speaker} />{/await}
      {/if}
      {#if call.recording !== undefined}
        <div class="flex items-center gap-3 rounded-[26px] bg-pill py-2 pr-2 pl-4 text-white">
          <span class="size-2.5 flex-none rounded-full bg-red" aria-hidden="true"></span>
          <p class="font-medium tabular-nums">{t.call.recording(stopwatch(Math.max(0, now - call.recording)))}</p>
          <Button look="island" class="h-11 px-4" aria-label={t.call.stopRecording} onclick={stopRecording}>{t.call.stopShowing}</Button>
        </div>
      {/if}
      {#if call.hold && !call.problem}
        {#await holdButton() then { default: Hold }}<Hold {call} />{/await}
      {/if}
      {#if !call.problem}
        <Pill lit island>
          {#if !call.hold}
            <Control
              icon={call.muted ? more.micOff : 'mic'}
              label={call.muted ? t.call.muted : t.call.mic}
              press={() => call.mute()}
              look={call.muted ? 'bg-white text-[#101214]' : undefined}
              pressed={call.muted}
            />
          {/if}
          {#if meeting}<Control icon="hand" label={t.meetings.pass} press={pass} />{/if}
          {#if shows && seen}
            <Control
              icon={shows === 'camera' ? more.camera : more.monitor}
              label={shows === 'camera' ? t.call.camera : t.call.showScreen}
              press={() => call.show(shows!)}
              look={call.showing ? 'bg-white text-[#101214]' : undefined}
              pressed={call.showing !== undefined}
            />
          {/if}
          <Control icon={more.keyboard} label={t.call.write} press={() => (writing = !writing)} pressed={writing} />
          {#if bringable.length > 0}<Control icon="userPlus" label={t.call.bring} press={() => (bringing = true)} />{/if}
          <Control icon={more.phoneOff} label={meeting ? t.meetings.finish : t.call.hangUp} press={finish} look="bg-red text-white" />
        </Pill>
      {/if}
    </footer>
  </main>
  {#if !narrow.current && meeting}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex (nothing in it takes the keyboard, which has to scroll it) -->
    <aside class="flex w-81 flex-none flex-col gap-3 overflow-y-auto" aria-label={t.meetings.agenda} tabindex="0">
      {#await side() then { default: Side }}<Side {meeting} controls={false} />{/await}
    </aside>
  {:else if !narrow.current && (others.length > 0 || call.shown || call.said)}
    <aside class="flex w-81 flex-none flex-col gap-3 overflow-y-auto">{@render cards()}</aside>
  {/if}
</div>
{#if bringing}
  {#await bringDialog() then { default: BringDialog }}<BringDialog {call} bots={bringable} onclose={() => (bringing = false)} />{/await}
{/if}
