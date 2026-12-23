<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { Activity, Agent } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import { doing } from '../conversation/describe'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import type { IconSource } from '../ui/icons'
  import { more } from '../ui/moreIcons'
  import Pill from '../ui/Pill.svelte'
  import Popover from '../ui/Popover.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import { bare, siteOf } from './address'
  import BrowserSide from './BrowserSide.svelte'
  import Notices from './Notices.svelte'
  import Ongoing from './Ongoing.svelte'
  import Screen from './Screen.svelte'
  import type { BrowserSession } from './session.svelte'
  import TabList from './TabList.svelte'

  type Props = {
    session: BrowserSession
    agent: Agent
    activity: Activity | undefined
    onroom: (width: number, height: number) => void
    leave: () => void
  }
  let { session, agent, activity, onroom, leave }: Props = $props()

  const app = useApp()
  const id = $props.id()
  const [tabsId, copyId, moreId, howId] = [`${id}-tabs`, `${id}-copy`, `${id}-more`, `${id}-how`]
  let tabsSheet = $state<HTMLElement>()
  let copySheet = $state<HTMLElement>()
  let moreSheet = $state<HTMLElement>()
  let screen = $state<ReturnType<typeof Screen>>()
  let typing = $state(false)

  const page = $derived(session.page)
  const site = $derived(siteOf(page.url))
  const step = $derived(activity?.state === 'working' ? activity.step : undefined)
  const guide = $derived<[IconSource, [string, string]][]>([
    ['hand', t.browser.guide.touch],
    ['search', t.browser.guide.zoom],
    ['ellipsis', t.browser.guide.hold],
    [more.keyboard, t.browser.guide.type],
    [more.mousePointer, t.browser.guide.pointer],
    [more.repeat, t.browser.giveTo(agent.name)],
  ])

  // What began in the sheet is watched on the page.
  $effect(() => {
    if (session.teaching || page.replay) moreSheet?.hidePopover()
  })

  function paste() {
    tabsSheet?.hidePopover()
    copySheet?.hidePopover()
    void session.paste()
  }

  function copy() {
    tabsSheet?.hidePopover()
    copySheet?.hidePopover()
    session.copy()
  }

  const copyLink = () => void navigator.clipboard.writeText(page.url).then(() => (session.note = t.browser.copied), () => (session.note = t.browser.copyFailed))
</script>

{#snippet clipboard()}
  <div class="flex gap-2">
    <Button class="h-11 flex-1 px-2" disabled={!page.held} onclick={paste}>{t.browser.pasteDevice}</Button>
    <Button class="h-11 flex-1 px-2" disabled={!page.held} onclick={copy}>{t.browser.copy}</Button>
  </div>
{/snippet}

{#snippet tile(icon: IconSource, label: string, onclick: () => void, disabled = false)}
  <button type="button" class="flex h-19 flex-1 flex-col items-center justify-center gap-1.5 rounded-[20px] bg-field text-13 font-medium disabled:opacity-60" {disabled} {onclick}>
    <Icon name={icon} size={22} />{label}
  </button>
{/snippet}

{#snippet round(icon: IconSource, label: string, onclick: () => void, disabled = false, chosen = false)}
  <IconButton {icon} {label} {disabled} size={52} iconSize={22} look={chosen ? 'strong' : 'raised'} {onclick} />
{/snippet}

<main class="flex min-h-0 min-w-0 flex-1 flex-col">
  <h1 class="sr-only">{t.browser.title}</h1>
  <header class="flex h-15 flex-none items-center gap-2.5 px-3">
    <IconButton icon="chevronLeft" label={t.browser.leave} size={44} iconSize={22} onclick={leave} />
    <Bot {agent} size={34} state={app.stateOf(agent.id)} />
    <div class="flex min-w-0 flex-1 flex-col">
      <span class="truncate text-16 leading-[21px] font-semibold">{agent.name}</span>
      {#if step}
        <span class="truncate text-13 leading-[18px] font-medium text-green-ink">{doing(step)}</span>
      {:else if site}
        <span class="truncate text-13 leading-[18px] text-muted">{t.browser.on(site)}</span>
      {/if}
    </div>
    <IconButton icon={more.lifeBuoy} label={t.browser.howTo} size={44} look="outline" popovertarget={howId} />
    <IconButton icon="ellipsis" label={t.browser.more} size={44} look="outline" popovertarget={moreId} />
  </header>

  {#if page.held}
    <div class="flex h-13 flex-none items-center gap-3 bg-orange-soft px-4">
      <p class="min-w-0 flex-1 font-medium text-orange-ink" role="status">{t.browser.yours}</p>
      <Button look="strong" class="h-10 px-4" onclick={() => session.send({ type: 'give' })}>{t.browser.give}</Button>
    </div>
  {/if}

  <Screen
    bind:this={screen}
    bind:typing
    tucked
    {page}
    {agent}
    pointing={session.pointing}
    bind:canvas={session.canvas}
    oninput={(input) => session.send({ type: 'input', input })}
    {onroom}
  />
  <Notices {session} />
  {#if session.teaching || page.replay}
    <div class="flex max-h-[45%] flex-none flex-col gap-2 overflow-y-auto px-3 pt-2">
      <Ongoing {session} {agent} />
    </div>
  {/if}

  {#if page.held}
    <div class="flex flex-none items-center justify-between px-4 py-3">
      {@render round(more.arrowLeft, t.browser.back, () => session.send({ type: 'back' }), !page.canBack)}
      {@render round(more.arrowRight, t.browser.forward, () => session.send({ type: 'forward' }), !page.canForward)}
      <IconButton icon={more.copy} label={t.browser.tools} size={52} iconSize={22} look="raised" popovertarget={copyId} />
      {@render round(more.keyboard, t.browser.typeKey, () => screen?.type(), false, typing)}
      <button type="button" class="flex size-13 flex-none items-center justify-center rounded-full border border-line bg-panel" aria-label={t.browser.tabs(page.tabs.length)} popovertarget={tabsId}>
        <span class="flex size-6 items-center justify-center rounded-[7px] border-2 border-current text-13 font-bold" aria-hidden="true">{page.tabs.length}</span>
      </button>
    </div>
  {:else if page.open}
    <div class="flex-none px-3 py-2.5 pb-[max(10px,env(safe-area-inset-bottom))]">
      <Pill lit={activity?.state === 'working'} title={t.browser.onPage(agent.name)} detail={site}>
        {#snippet lead()}<Bot {agent} size={40} state={app.stateOf(agent.id)} />{/snippet}
        {#snippet end()}
          {#if app.participates}
            <button type="button" class="finger h-11 flex-none rounded-full bg-white px-4 font-semibold text-[#101214]" onclick={() => session.send({ type: 'take' })}>
              {t.browser.take}
            </button>
          {/if}
        {/snippet}
      </Pill>
    </div>
  {/if}
</main>

<Popover id={tabsId} sheet bind:element={tabsSheet}>
  <div class="flex flex-col gap-2 px-1.5">
    <form
      class="flex h-11 items-center gap-2 rounded-full bg-field pr-1 pl-4"
      onsubmit={(event) => {
        event.preventDefault()
        const written = new FormData(event.currentTarget).get('url')
        tabsSheet?.hidePopover()
        session.go(String(written))
      }}
    >
      {#if page.url.startsWith('https:')}<span class="flex text-muted"><Icon name={more.lock} size={15} /></span>{/if}
      <input name="url" class="min-w-0 flex-1 bg-transparent font-mono text-13" aria-label={t.browser.address} value={bare(page.url)} readonly={!app.participates} autocomplete="off" autocapitalize="off" spellcheck="false" />
      <IconButton icon="retry" label={t.browser.reload} size={36} iconSize={16} disabled={!page.open || !app.participates} onclick={() => session.send({ type: 'reload' })} />
    </form>
    {#if app.participates}
      <div class="flex gap-2 py-2">
        {@render tile('plus', t.browser.newTab, () => (tabsSheet?.hidePopover(), session.send({ type: 'newTab' })))}
        {@render tile(more.link, t.browser.copyLink, copyLink, !site)}
        {@render tile(more.externalLink, t.browser.openHere, () => void window.open(page.url, '_blank', 'noopener,noreferrer'), !site)}
      </div>
      <TabList tabs={page.tabs} send={(command) => (tabsSheet?.hidePopover(), session.send(command))} />
      <div class="pt-3">{@render clipboard()}</div>
    {/if}
  </div>
</Popover>

<Popover id={copyId} sheet bind:element={copySheet}>
  <div class="px-1.5">{@render clipboard()}</div>
</Popover>

<Popover id={moreId} sheet bind:element={moreSheet}>
  <div class="flex flex-col gap-3 px-1.5">
    {#if page.held}
      <SwitchLine name={t.browser.pointer} get={() => session.pointing} set={(on) => (session.pointing = on)} />
      <Button class="h-11 flex-none" onclick={() => screen?.center()}>{t.browser.center}</Button>
    {/if}
    {#if app.participates}
      <SwitchLine name={t.browser.whole} get={() => page.whole} set={(on) => session.send({ type: 'whole', on })} />
    {/if}
    <BrowserSide {session} {agent} participates={app.participates} />
  </div>
</Popover>

<Popover id={howId} sheet>
  <div class="flex flex-col gap-0.5 px-2">
    <div class="flex items-center gap-3">
      <h2 class="min-w-0 flex-1 text-20 font-semibold">{t.browser.howTo}</h2>
      <IconButton icon="x" label={t.close} size={44} iconSize={20} popovertarget={howId} />
    </div>
    <ul>
      {#each guide as [icon, [title, text]] (title)}
        <li class="flex items-start gap-3.5 py-2.5">
          <span class="flex pt-0.5"><Icon name={icon} size={22} /></span>
          <span class="flex min-w-0 flex-col">
            <span class="text-16 leading-[22px] font-semibold">{title}</span>
            <span class="text-14 leading-5 text-muted">{text}</span>
          </span>
        </li>
      {/each}
    </ul>
  </div>
</Popover>
