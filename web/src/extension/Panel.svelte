<script lang="ts">
  import { conversationHref } from '../lib/route'
  import { t } from '../lib/texts'
  import { extensionWords } from '../lib/words/pages/extension'
  import { doing } from '../conversation/describe'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Field from '../ui/Field.svelte'
  import Icon from '../ui/Icon.svelte'
  import Logo from '../ui/Logo.svelte'
  import type { IconSource } from '../ui/icons'
  import { more } from '../ui/moreIcons'
  import type { Panel } from './linked.svelte'

  let { panel }: { panel: Panel } = $props()

  const words = extensionWords(window.language)

  let address = $state('')
  let code = $state('')
  let badAddress = $state(false)
  /** What is to be done in the tab, being written. */
  let asked = $state<string>()

  const held = $derived(panel.held)
  const here = $derived(held !== undefined && held.tabId === panel.tab?.id)
  const usable = $derived(panel.stage === 'ready' && panel.bot !== null && panel.reach === 'ready')
  const face = $derived.by(() => {
    const { activity, working } = panel
    if (!activity) return working ? 'thinking' : 'done'
    if (activity.state === 'working') return 'working'
    return activity.state === 'waiting' ? 'waiting' : 'done'
  })
  const at = $derived.by(() => {
    const { activity, working } = panel
    switch (activity?.state) {
      case 'working':
        return activity.step ? doing(activity.step) : t.botState.thinking
      case 'waiting':
        return words.waiting
      case 'queued':
      case 'held':
      case 'paused':
      case 'limit':
        return words.queued
      case 'failed':
      case 'stopped':
        return words.stopped
      default:
        return !activity && working ? t.botState.thinking : words.done
    }
  })
  const notice = $derived(
    panel.notice === 'kept' ? words.kept : panel.notice === 'page' ? words.forbidden : panel.notice === 'noBot' ? words.noBot : panel.notice && words.failed,
  )

  function link(event: SubmitEvent) {
    event.preventDefault()
    badAddress = !panel.link(address, code)
  }

  function act(event: SubmitEvent) {
    event.preventDefault()
    const text = asked?.trim()
    if (!text) return
    asked = undefined
    void panel.give(words.actAsked(text))
  }
</script>

{#snippet row(icon: IconSource, label: string, onclick: () => void, expanded?: boolean)}
  <button type="button" class="flex h-12 flex-none items-center gap-3 rounded-[18px] bg-field px-3.5 text-left font-semibold disabled:opacity-60" disabled={!usable} aria-expanded={expanded} {onclick}>
    <Icon name={icon} class="text-muted" />
    {label}
  </button>
{/snippet}

<main class="flex h-full flex-col gap-3.5 overflow-y-auto bg-panel p-5">
  {#if (panel.stage === 'unlinked' || panel.stage === 'linking') && panel.site}
    <div class="flex flex-1 flex-col items-center justify-center gap-3.5 text-center">
      <Logo size={56} />
      <h1 class="text-20 font-semibold">{words.account.title}</h1>
      <p class="text-muted">{words.account.what}</p>
      <div role="status" class="contents">
        {#if panel.account}<p class="text-13 text-muted">{words.account[panel.account]}</p>{/if}
        {#if panel.unreachable}<p class="text-13 text-muted">{words.unreachable}</p>{/if}
      </div>
      {#if panel.refused}<Alert>{words.account.refused}</Alert>{/if}
      <Button look="strong" class="h-12 w-full px-4.5" aria-busy={panel.stage === 'linking'} onclick={() => void panel.enter()}>{words.account.enter}</Button>
    </div>
  {:else if panel.stage === 'unlinked' || panel.stage === 'linking'}
    <h1 class="text-18 font-semibold">{words.link.title}</h1>
    <p class="text-13 text-muted">{words.link.how}</p>
    <form class="flex flex-col gap-3.5" onsubmit={link}>
      <Field label={words.link.address}>
        {#snippet children(field)}
          <input class="control h-12" autocomplete="off" spellcheck="false" required placeholder="http://localhost:4317" {...field} bind:value={address} />
        {/snippet}
      </Field>
      <Field label={words.link.code}>
        {#snippet children(field)}
          <input class="control h-12 tabular-nums" inputmode="numeric" autocomplete="one-time-code" required maxlength="6" {...field} bind:value={code} />
        {/snippet}
      </Field>
      {#if badAddress}<Alert>{words.link.badAddress}</Alert>{/if}
      {#if panel.refused}<Alert>{words.link.refused}</Alert>{/if}
      {#if panel.unreachable}<Alert>{words.unreachable}</Alert>{/if}
      <Button type="submit" look="strong" class="h-11 px-4.5" disabled={panel.stage === 'linking'}>{words.link.link}</Button>
    </form>
  {:else}
    <h1 class="sr-only">{words.title}</h1>
    <div role="status" class="contents">
      {#if held}
        <div class="flex h-16 flex-none items-center gap-3 rounded-[32px] bg-pill pr-2 pl-3 text-white">
          <Bot agent={held.bot} size={40} state={face} still={face === 'done'} />
          <div class="flex min-w-0 flex-1 flex-col">
            <p class="truncate leading-5 font-semibold">{here ? words.inThisTab(held.bot.name) : words.inAnotherTab(held.bot.name)}</p>
            <p class="truncate text-13 leading-[18px] text-pill-muted">{at}</p>
          </div>
          <Button look="light" class="h-11 px-4" onclick={() => panel.take()}>{words.takeOver}</Button>
        </div>
      {/if}
      {#if panel.unreachable}<p class="text-13 text-muted">{words.unreachable}</p>{/if}
    </div>
    {#if panel.stage === 'ready' && !panel.bot}
      <p class="text-13 text-muted">{words.noBot} <a class="font-medium text-blue-ink underline" href={panel.server} target="_blank" rel="noreferrer">{words.openProgram}</a></p>
    {/if}
    <div class="flex flex-col gap-2">
      {@render row('sparkle', words.summarize, () => void panel.give(words.summarizeAsked))}
      {@render row(more.bookmark, words.keep, () => panel.keep())}
      {@render row(more.mousePointer, words.act, () => (asked = asked === undefined ? '' : undefined), asked !== undefined)}
    </div>
    {#if asked !== undefined}
      <form class="flex items-center gap-2" onsubmit={act}>
        <!-- Opened by the row above, so the typing starts in it. -->
        <!-- svelte-ignore a11y_autofocus -->
        <input class="control h-12 min-w-0 flex-1" aria-label={words.actLabel} placeholder={words.actLabel} autocomplete="off" autofocus bind:value={asked} />
        <Button type="submit" look="strong" class="h-11 px-4">{words.send}</Button>
      </form>
    {/if}
    <div role="status" class="contents">
      {#if notice}<p class="text-13 text-muted">{notice}</p>{/if}
    </div>
    {#if held && face !== 'working' && face !== 'thinking'}
      <a class="text-13 font-medium text-blue-ink" href="{panel.server}/{conversationHref(held.conversation)}" target="_blank" rel="noreferrer">{words.seeConversation}</a>
    {/if}
    {#if panel.stage === 'ready' && panel.reach !== 'ready'}
      <p class="text-13 leading-[19px] text-ink">{panel.reach === 'forbidden' ? words.forbidden : words.notGiven}</p>
    {/if}
    <p class="text-13 leading-[19px] text-muted">{words.never}</p>
  {/if}
</main>
