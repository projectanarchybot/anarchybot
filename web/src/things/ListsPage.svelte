<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import type { Item, KindCount, Workspace } from '../lib/protocol'
  import { APPS, conversationHref, listHref, newId, READY_LIST, taskHref } from '../lib/route'
  import SectionPage from '../SectionPage.svelte'
  import Alert from '../ui/Alert.svelte'
  import Examples from '../ui/Examples.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import NameDialog from '../ui/NameDialog.svelte'
  import WindowedList from '../ui/WindowedList.svelte'
  import { helperOf } from './ask'
  import Changes from './Changes.svelte'
  import { describe, listOf } from './describe'
  import type { IconSource } from '../ui/icons'
  import { READY_KINDS, SCREEN_KINDS, type ReadyKind, type Tone } from './kinds'
  import ListView from './ListView.svelte'
  import MenuCard from './MenuCard.svelte'
  import { namesOf } from './me'
  import Row from './Row.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const doing = new Asking()

  // Derived, so that only another revision asks again.
  const rev = $derived(workspace.itemsRev)
  const counts = latest(() => {
    void rev
    return () => app.ask({ type: 'itemLists' })
  })

  /** The lists of the person, each once whatever the case it was written in. */
  const own = $derived.by(() => {
    const found = new Map<string, KindCount>()
    for (const one of counts.value ?? []) {
      if (one.kind !== 'entry' && one.kind !== 'list') continue
      const key = one.list.toLowerCase()
      const known = found.get(key)
      const open = one.kind === 'entry' ? one.open : 0
      found.set(key, { ...one, open: open + (known?.open ?? 0), everybody: one.everybody || (known?.everybody ?? false) })
    }
    return [...found.values()]
  })
  const ready = $derived(
    READY_KINDS.map((kind) => {
      const of = (counts.value ?? []).filter((one) => one.kind === kind)
      const sum = (pick: (one: KindCount) => number) => of.reduce((all, one) => all + pick(one), 0)
      // What is kept to be had is counted whole; what waits, only what still does.
      const count = sum((one) => (kind === 'contact' || kind === 'habit' ? one.total : one.open))
      return { kind, count, everybody: of.some((one) => one.everybody) }
    }),
  )

  const OWN_TONES: Tone[] = ['violet', 'blue', 'pink', 'green', 'orange', 'yellow']
  const ownLook = (name: string, at: number): { icon: IconSource; tone: Tone } => ({
    icon: t.things.shopping.includes(name.toLowerCase()) ? 'shoppingBasket' : at % 3 === 1 ? more.luggage : more.gift,
    tone: OWN_TONES[at % OWN_TONES.length]!,
  })

  const routeId = $derived(app.route.page === 'lists' ? app.route.id : undefined)
  /** On a wide screen, the first list is open. */
  const chosen = $derived(routeId ?? (narrow.current || counts.value === undefined ? undefined : (own[0]?.list ?? READY_LIST + READY_KINDS[0])))
  const readyKind = $derived(chosen?.startsWith(READY_LIST) ? (chosen.slice(1) as ReadyKind) : undefined)
  const name = $derived(readyKind ? '' : (chosen ?? ''))
  const count = $derived(own.find((one) => one.list.toLowerCase() === name.toLowerCase()))

  const changes = latest(() => {
    void rev
    const kind = readyKind ?? 'entry'
    const list = name
    return chosen === undefined ? undefined : () => app.ask({ type: 'itemChanges', kind, list })
  })

  let words = $state('')
  let creating = $state(false)
  let searching = $state(false)
  const names = $derived(namesOf(app))
  const found = latest(() => {
    void rev
    const text = words.trim()
    return text === '' ? undefined : () => app.ask({ type: 'items', text })
  }, 150)

  async function create(list: string, everybody = false) {
    creating = false
    const item = { id: newId(), version: 0, kind: 'list', title: list, list, everybody }
    if (await doing.run(() => app.ask({ type: 'saveItem', item }))) location.hash = listHref(list)
  }

  const helper = $derived(helperOf(app))
  const nothing = $derived(counts.value !== undefined && own.length === 0 && ready.every((one) => one.count === 0))

  function goTo(item: Item) {
    words = ''
    // A meal has no list of its own: it is in the conversation that noted it.
    if (item.kind === 'meal' && item.conversationId) location.hash = conversationHref(item.conversationId)
    else location.hash = item.kind === 'task' ? taskHref(item.id) : listHref(listOf(item))
  }
</script>

{#snippet line(href: string, look: { icon: IconSource; tone: Tone }, title: string, count: number, everybody: boolean, on: boolean)}
  <li>
    <a
      {href}
      class={['flex h-14 items-center gap-3 rounded-[18px] px-2.5', on && 'bg-card shadow-[0_1px_3px_#0000001a]']}
      aria-current={on ? 'page' : undefined}
    >
      <IconTile icon={look.icon} tone={look.tone} />
      <span class={['min-w-0 flex-1 truncate max-mid:text-16', on ? 'font-semibold' : 'font-medium']}>{title}</span>
      {#if everybody}<Icon name="users" size={15} class="flex-none text-muted" />{/if}
      <span class="text-13 text-muted tabular-nums">{count}</span>
    </a>
  </li>
{/snippet}

{#snippet lists()}
  <div class="flex h-9 flex-none items-center px-2.5">
    <h2 class="flex-1 text-13 font-medium text-muted">{t.things.yourLists}</h2>
    {#if app.participates}<IconButton icon="plus" label={t.things.createList} size={32} iconSize={17} onclick={() => (creating = true)} />{/if}
  </div>
  <ul class={['flex flex-col gap-0.5', narrow.current && 'rounded-[22px] surface px-1.5 py-1']}>
    {#each own as one, at (one.list)}
      {@render line(listHref(one.list), ownLook(one.list, at), one.list, one.open, one.everybody, !narrow.current && chosen === one.list)}
    {/each}
  </ul>
  <h2 class="flex h-9 flex-none items-center px-2.5 text-13 font-medium text-muted">{t.things.readyLists}</h2>
  <ul class={['flex flex-col gap-0.5', narrow.current && 'rounded-[22px] surface px-1.5 py-1']}>
    {#each ready as one (one.kind)}
      {@render line(listHref(READY_LIST + one.kind), SCREEN_KINDS[one.kind], t.things.ready[one.kind], one.count, one.everybody, !narrow.current && readyKind === one.kind)}
    {/each}
  </ul>
  {#if nothing && app.participates && helper}
    <div class="pt-3">
      <Examples
        label={t.things.examplesTitle}
        examples={t.things.listExamples.map((one) => ({ key: one.name, agent: helper, name: one.name, detail: one.detail }))}
        onuse={(key) => void create(key, true)}
      />
    </div>
  {/if}
{/snippet}

{#snippet results()}
  {#if found.value}
    {#if found.value.length === 0}<p class="px-3 py-4 text-muted">{t.things.nothingFound}</p>{/if}
    <WindowedList items={found.value} label={t.things.found} gap={6} {row} />
  {/if}
{/snippet}

{#snippet row(item: Item)}
  <Row view={describe(item, roughNow(), names.mine)} onopen={() => goTo(item)} />
{/snippet}

{#snippet search()}
  <label class="flex h-11 flex-none items-center gap-2.5 rounded-full border border-line bg-panel px-3.5 text-muted">
    <Icon name="search" size={17} />
    <!-- svelte-ignore a11y_autofocus (on a phone it was just asked for) -->
    <input class="min-w-0 flex-1 bg-transparent text-ink outline-none placeholder:text-muted max-mid:text-16" type="search" aria-label={t.things.searchAll} placeholder={t.things.searchAll} autofocus={narrow.current} bind:value={words} />
  </label>
{/snippet}

{#snippet actions()}
  <div class="flex items-center gap-2">
    <IconButton icon="search" label={t.things.searchAll} size={44} pressed={searching} onclick={() => ((searching = !searching), (words = ''))} />
    {#if app.participates}<IconButton icon="plus" label={t.things.note} keys="N" size={44} look="strong" onclick={() => (app.noting = true)} />{/if}
  </div>
{/snippet}

{#if narrow.current && routeId !== undefined}
  <ListView {name} ready={readyKind} {count} changes={changes.value ?? []} {rev} />
{:else if narrow.current}
  <SectionPage app="listas" back={APPS} aside={actions}>
    <div class="flex h-full flex-col gap-1">
      {#if counts.failure ?? doing.failure}<Alert>{counts.failure ?? doing.failure}</Alert>{/if}
      {#if searching}{@render search()}{/if}
      {#if searching && words.trim() !== ''}{@render results()}{:else}{@render lists()}{/if}
    </div>
  </SectionPage>
{:else}
  <nav class="flex w-69 flex-none flex-col gap-0.5 overflow-y-auto py-1" aria-label={t.apps.listas}>
    {@render search()}
    {#if counts.failure ?? doing.failure}<Alert>{counts.failure ?? doing.failure}</Alert>{/if}
    {@render lists()}
  </nav>
  <main class="flex min-h-0 min-w-0 flex-1 flex-col">
    {#if words.trim() !== ''}
      <div class="flex min-h-0 flex-1 flex-col gap-2 overflow-hidden rounded-[24px] surface p-3">{@render results()}</div>
    {:else if chosen !== undefined}
      {#key chosen}<ListView {name} ready={readyKind} {count} changes={changes.value ?? []} {rev} />{/key}
    {/if}
  </main>
  <aside class="flex w-72 flex-none flex-col gap-3 overflow-y-auto wide:w-90" aria-label={t.things.changed}>
    {#if !readyKind && t.things.shopping.includes(name.toLowerCase())}<MenuCard list={name} everybody={count?.everybody ?? true} {rev} />{/if}
    <Changes changes={changes.value ?? []} />
  </aside>
{/if}

{#if creating}
  <NameDialog title={t.things.createList} onclose={() => (creating = false)} onsave={(list) => void create(list)} />
{/if}
