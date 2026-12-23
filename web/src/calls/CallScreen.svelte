<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { stopwatch } from '../lib/format'
  import { t } from '../lib/page-texts'
  import { conversationHref } from '../lib/route'
  import ApprovalCard from '../conversation/ApprovalCard.svelte'
  import Composer from '../conversation/Composer.svelte'
  import { describe, doing } from '../conversation/describe'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import type { IconSource } from '../ui/icons'
  import { parsePage } from '../lib/markdown'
  import Markdown from '../ui/Markdown.svelte'
  import { more } from '../ui/moreIcons'
  import Pill from '../ui/Pill.svelte'
  import Face from './Face.svelte'
  import type { CallSession } from './session.svelte'

  type Props = { conversation: ConversationView; call: CallSession }
  let { conversation, call }: Props = $props()

  const app = useApp()
  const agent = $derived(app.agent(call.agentId))
  const back = $derived(conversationHref(conversation.id))
  let writing = $state(false)
  let field = $state<HTMLTextAreaElement>()

  const shown = $derived(parsePage(call.shown))
  /** Who else is at work while these two talk. */
  const others = $derived(
    conversation.activities.filter((one) => one.state === 'working' && one.agentId !== call.agentId),
  )
  const answering = $derived(conversation.activities.some((one) => one.agentId === call.agentId && one.state === 'working'))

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

  function keys(event: KeyboardEvent) {
    if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey) return
    if (event.key === 'Escape') location.hash = back
    else if (event.key.toLowerCase() === 'm' && !(event.target instanceof HTMLTextAreaElement)) call.mute()
  }
</script>

<svelte:window onkeydown={keys} />

{#snippet control(icon: IconSource, label: string, press: () => void, look = 'bg-pill-field text-white', pressed?: boolean)}
  <button type="button" class="flex w-21 flex-col items-center gap-1.5 max-mid:w-19" aria-pressed={pressed} onclick={press}>
    <span class={['flex size-14 items-center justify-center rounded-full max-mid:size-15', look]}><Icon name={icon} size={22} /></span>
    <span class="text-12 font-medium text-pill-muted">{label}</span>
  </button>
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
              <span class="block truncate text-13">{describe(activity, (id) => app.agent(id)).title}</span>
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
    <h1 class="sr-only">{t.call.title(agent.name)}</h1>
    <header class="flex h-15 flex-none items-center gap-2 px-3 mid:h-[72px] mid:px-6">
      {#if narrow.current}
        <IconButton icon="chevronDown" label={t.call.minimize} size={44} iconSize={22} href={back} />
      {/if}
      <div class="min-w-0 flex-1 max-mid:text-center">
        <p class="truncate text-18 font-semibold max-mid:text-16">{agent.name}</p>
        <p class="truncate text-13 text-muted">{narrow.current ? stopwatch(call.time) : conversation.title}</p>
      </div>
      {#if narrow.current}
        <span class="size-11 flex-none"></span>
      {:else}
        <p class="px-2 text-18 font-medium text-muted tabular-nums">{stopwatch(call.time)}</p>
        <IconButton icon={more.shrink} label={t.call.minimize} look="outline" size={44} href={back} />
      {/if}
    </header>

    <!-- svelte-ignore a11y_no_noninteractive_tabindex (reachable by keyboard so it can be scrolled) -->
    <div class="flex min-h-0 flex-1 flex-col items-center gap-5 overflow-y-auto px-7" role="region" aria-label={t.call.title(agent.name)} tabindex="0">
      <div class="my-auto flex w-full flex-col items-center gap-5 py-3">
        <Face {agent} {call} />
        {#if call.problem}
          <div class="flex max-w-105 flex-col items-center gap-3">
            <Alert>{call.problem}</Alert>
            <Button onclick={() => call.hangUp()}>{t.back}</Button>
          </div>
        {:else}
          <!-- The face says the rest. -->
          {#if call.state === 'calling' || call.state === 'onHold'}
            <p class="text-13 font-medium text-muted" aria-hidden="true">{t.call.states[call.state]}</p>
          {/if}
          <!-- Read by the eyes only: the voice is saying it. -->
          <div class="w-full max-w-150 text-center text-[24px] leading-[34px] font-medium max-mid:text-20 max-mid:leading-7" aria-hidden="true">
            {#if call.current}
              <p>{call.current.text}</p>
            {:else if narrow.current}
              <p>{call.said}</p>
            {/if}
            {#if call.next}<p class="text-outline">{call.next.text}</p>{/if}
          </div>
          {#if call.endingSoon !== undefined}<p class="text-13 text-muted">{t.call.endingSoon(call.endingSoon)}</p>{/if}
        {/if}
      </div>
      {#if narrow.current}
        <div class="flex w-full flex-col gap-3 pb-3">{@render cards()}</div>
      {/if}
    </div>

    <!-- What changes without being asked for, said once, and never over the voice of the bot. -->
    <p class="sr-only" role="status">
      {call.unheard ? t.call.noSound : call.endingSoon !== undefined ? t.call.endingSoon(call.endingSoon) : call.state === 'speaking' || call.state === 'listening' ? '' : t.call.states[call.state]}
    </p>

    <footer class="mx-auto flex w-full max-w-180 flex-none flex-col items-center gap-3 px-3 pb-7 mid:pb-6">
      {#if asked?.approval && answered === asked.approval.id && app.participates}
        <div class="w-full">
          {#key asked.approval.id}
            <ApprovalCard approval={asked.approval} agentName={app.agent(asked.agentId ?? call.agentId).name} onleave={() => (answered = undefined)} />
          {/key}
        </div>
      {/if}
      {#if call.muted && call.unheard}
        <div class="flex h-15 w-full max-w-105 items-center gap-3 rounded-[30px] border-[1.5px] border-orange bg-panel pr-2 pl-4">
          <span class="text-orange-ink"><Icon name={more.micOff} size={20} /></span>
          <p class="min-w-0 flex-1">
            <span class="block truncate font-semibold">{t.call.noSound}</span>
            <span class="block truncate text-13 text-muted">{t.call.notHeard(agent.name)}</span>
          </p>
          <Button look="strong" class="h-11 px-4.5" onclick={() => call.mute()}>{t.call.unmute}</Button>
        </div>
      {/if}
      {#if writing}
        <div class="w-full">
          <Composer
            {conversation}
            bind:field
            onsend={(text) => app.send(conversation, text, answering ? call.agentId : undefined)}
          />
        </div>
      {/if}
      {#if !call.problem}
        <Pill lit island>
          {@render control(
            call.muted ? more.micOff : 'mic',
            call.muted ? t.call.muted : t.call.mic,
            () => call.mute(),
            call.muted ? 'bg-white text-[#101214]' : undefined,
            call.muted,
          )}
          {@render control(more.keyboard, t.call.write, () => (writing = !writing), undefined, writing)}
          {@render control(more.phoneOff, t.call.hangUp, () => call.hangUp(), 'bg-red text-white')}
        </Pill>
      {/if}
    </footer>
  </main>
  {#if !narrow.current && (others.length > 0 || call.shown || call.said)}
    <aside class="flex w-81 flex-none flex-col gap-3 overflow-y-auto">{@render cards()}</aside>
  {/if}
</div>
