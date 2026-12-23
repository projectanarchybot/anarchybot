<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { apps, appsFor, inBar, type AppEntry, type AppKey } from '../lib/apps'
  import type { Routine, Workspace } from '../lib/protocol'
  import { monthName, usd } from '../lib/format'
  import { SETTINGS } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Tabs from '../shell/Tabs.svelte'
  import AppIcon from '../ui/AppIcon.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Count from '../ui/Count.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Tag from '../ui/Tag.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const main = $derived(app.assistantId === undefined ? undefined : app.agent(app.assistantId))
  let query = $state('')
  /** Each card offers to be put in the bar, or taken out of it. */
  let arranging = $state(false)
  let routines = $state.raw<Routine[]>([])
  let waitingCards = $state(0)
  let automationsOn = $state(0)

  $effect(() => {
    void workspace.itemsRev
    app.ask({ type: 'items', stage: 'waiting' }).then(
      (latest) => (waitingCards = latest.length),
      () => {},
    )
  })

  $effect(() => {
    void workspace.automationsRev
    app.ask({ type: 'automations' }).then(
      (latest) => (automationsOn = latest.list.filter((one) => one.on).length),
      () => {},
    )
  })

  $effect(() => {
    void workspace.routinesRev
    app.ask({ type: 'routines' }).then(
      (latest) => (routines = latest.list),
      () => {},
    )
  })

  const shown = $derived(new Set(inBar(app.advanced, app.bar).map((one) => one.key)))
  const wanted = $derived(query.trim().toLowerCase())
  const listed = $derived(
    appsFor(app.advanced).filter((one) => one.group !== 'fixed' || one.key === 'conversas'),
  )
  const matching = $derived(listed.filter((one) => t.apps[one.key].toLowerCase().includes(wanted)))
  const sections = $derived(
    [
      { title: t.appsPage.work, note: '', list: matching.filter((one) => one.group === 'work' || one.key === 'conversas') },
      { title: t.appsPage.life, note: '', list: matching.filter((one) => one.group === 'life') },
      { title: t.appsPage.more, note: t.appsPage.moreNote, list: matching.filter((one) => one.group === 'more') },
    ].filter((section) => section.list.length > 0),
  )

  /** How much waits for the person, told at the corner of its card by a number. */
  const waitingIn = (key: AppKey): number => (key === 'conversas' ? app.requestsWaiting : key === 'quadro' ? waitingCards : 0)

  /** What the app has going on, said at the corner of its card. */
  function now(key: AppKey): { text: string; tone: 'field' | 'orange' | 'green' } | undefined {
    if (key === 'sobre') {
      return workspace.proposals ? { text: t.proposalsWaiting(workspace.proposals), tone: 'orange' } : undefined
    }
    if (key === 'uso') {
      const spend = workspace.spend
      return spend ? { text: t.spentIn(usd(spend.usedUsd, spend.estimated), monthName(Date.now())), tone: 'field' } : undefined
    }
    if (key === 'rotinas' || key === 'automacoes') {
      const on = key === 'rotinas' ? routines.filter((one) => one.on).length : automationsOn
      return on > 0 ? { text: t.appsPage.on(on), tone: 'field' } : undefined
    }
    if (key === 'fluxos') {
      const going = (workspace.runs ?? []).filter((one) => one.state === 'running').length
      return going > 0 ? { text: t.appsPage.going(going), tone: 'green' } : undefined
    }
    return undefined
  }

  function keep(key: AppKey, inIt: boolean) {
    const chosen = apps.filter((one) => one.group !== 'fixed' && shown.has(one.key)).map((one) => one.key)
    app.chooseBar(inIt ? [...chosen, key] : chosen.filter((other) => other !== key))
  }
</script>

{#snippet card(one: AppEntry)}
  {const state = $derived(now(one.key))}
  {const waiting = $derived(waitingIn(one.key))}
  <!-- On a phone an app is its drawing and its name, except where it offers a button. -->
  {const small = $derived(!arranging && (one.group !== 'more' || shown.has(one.key)))}
  <li
    class={[
      'relative flex flex-col rounded-[26px] border-line bg-card mid:min-h-39 mid:gap-3.5 mid:border mid:p-4.5',
      small ? 'max-mid:items-center max-mid:gap-1.5 max-mid:bg-transparent max-mid:text-center' : 'col-span-2 gap-3.5 border p-4.5',
    ]}
  >
    <div class={['flex items-start gap-2', small && 'max-mid:justify-center']}>
      <AppIcon app={one} size={small && narrow.current ? 64 : 52} />
      <span class={['flex-1', small && 'max-mid:hidden']}></span>
      {#if arranging || (one.group === 'more' && !shown.has(one.key))}
        <!-- Above the link that covers the card. -->
        <span class="relative z-10">
          <Button
            class="h-10 px-4.5"
            aria-label={t.appsPage[shown.has(one.key) ? 'takeOutNamed' : 'putNamed'](t.apps[one.key])}
            onclick={() => keep(one.key, !shown.has(one.key))}
          >
            {shown.has(one.key) ? t.appsPage.takeOut : t.appsPage.put}
          </Button>
        </span>
      {:else if waiting > 0}
        <span class="max-mid:absolute max-mid:top-0 max-mid:right-1">
          <Count value={waiting} solid /><span class="sr-only">{t.waitingForYou}</span>
        </span>
      {:else if state}
        <span class="max-mid:hidden">
          <Tag tone={state.tone}>
            {#if state.tone === 'green'}<span class="size-[7px] rounded-full bg-green"></span>{/if}{state.text}
          </Tag>
        </span>
      {/if}
    </div>
    <div class="flex flex-col gap-0.5">
      <a class={['font-semibold after:absolute after:inset-0 after:rounded-[26px] mid:text-16', small ? 'max-mid:text-13' : 'text-16']} href={one.href}>{t.apps[one.key]}</a>
      <p class={['text-13 text-muted', small && 'max-mid:hidden']}>{t.appNotes[one.key]}</p>
    </div>
  </li>
{/snippet}

<div class="flex min-h-0 min-w-0 flex-1 flex-col max-mid:h-full">
  <main class="flex min-h-0 flex-1 flex-col mid:overflow-hidden mid:rounded-[24px] mid:surface">
    <header class="flex flex-none flex-wrap items-center gap-3 px-8 pt-7 pb-4.5 max-mid:px-4 max-mid:pt-3">
      <div class="min-w-0 flex-1">
        <h1 class="text-28 font-semibold">{t.apps.apps}</h1>
        <p class="text-15 text-muted max-mid:hidden">{t.appsPage.note}</p>
      </div>
      <label class="flex h-11 w-75 items-center gap-2.5 rounded-full border border-outline px-4 text-muted max-mid:order-last max-mid:w-full">
        <Icon name="search" size={17} />
        <input class="min-w-0 flex-1 bg-transparent text-ink outline-none placeholder:text-muted max-mid:text-16" type="search" aria-label={t.appsPage.search} placeholder={t.appsPage.search} bind:value={query} />
      </label>
      <Button look="quiet" class="h-11 px-3" aria-pressed={arranging} onclick={() => (arranging = !arranging)}>{arranging ? t.appsPage.arranged : t.appsPage.arrange}</Button>
      {#if narrow.current}<IconButton icon="settings" label={t.settings} size={44} href={SETTINGS} />{/if}
    </header>
    <div class="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-8 pb-6 max-mid:px-4">
      {#each sections as section (section.title)}
        <section class="flex flex-col gap-3">
          <div class="flex min-h-8 flex-wrap items-center gap-2.5">
            <h2 class="text-16 font-semibold">{section.title}</h2>
            {#if section.note}<p class="text-muted">{section.note}</p>{/if}
          </div>
          <ul class="grid grid-cols-[repeat(auto-fill,minmax(200px,1fr))] gap-3 max-mid:grid-cols-4">
            {#each section.list as one (one.key)}{@render card(one)}{/each}
          </ul>
        </section>
      {/each}
      {#if narrow.current && main && app.participates}
        <a class="flex flex-none items-center gap-3 rounded-[22px] border border-line bg-card p-3.5" href="#/" onclick={() => (app.wantsToWrite = true)}>
          <Bot agent={main} size={44} state="listening" />
          <span class="min-w-0 flex-1">{t.appsPage.tip}</span>
        </a>
      {/if}
    </div>
  </main>
  {#if narrow.current}<Tabs />{/if}
</div>
