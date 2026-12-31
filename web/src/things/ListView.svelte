<script lang="ts">
  import { tongueOf } from '../lib/tongue'
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import { everyItem } from '../lib/everyItem'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import type { Item, KindCount, ListChange } from '../lib/protocol'
  import { LISTS, newId, taskHref } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Confirm from '../ui/Confirm.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Modal from '../ui/Modal.svelte'
  import { more } from '../ui/moreIcons'
  import NameDialog from '../ui/NameDialog.svelte'
  import RowMenu from '../ui/RowMenu.svelte'
  import WindowedList from '../ui/WindowedList.svelte'
  import Changes from './Changes.svelte'
  import { ago } from './dates'
  import { describe, doneToday, textOf } from './describe'
  import ItemForm from './ItemForm.svelte'
  import MenuCard from './MenuCard.svelte'
  import type { KindName, ReadyKind } from './kinds'
  import { namesOf } from './me'
  import Talk from '../voice/Talk.svelte'
  import { dictated } from '../voice/talking'
  import Row from './Row.svelte'
  import { quantityOf, splitMany } from './understand'

  /** A list of the person, by its name, or one of the ready ones, by its kind. */
  type Props = {
    name: string
    ready?: ReadyKind
    /** What the server counts of this list. */
    count?: KindCount
    changes: ListChange[]
    rev: number | undefined
  }
  let { name, ready, count, changes, rev }: Props = $props()

  const app = useApp()
  const doing = new Asking()
  const kind = $derived<KindName>(ready ?? 'entry')

  const items = latest(() => {
    void rev
    const filter = ready ? { kind: ready } : { kind: 'entry', list: name }
    return () => everyItem(app, filter)
  })
  const names = $derived(namesOf(app))
  const everybody = $derived(count?.everybody ?? true)
  const open = $derived((items.value ?? []).filter((one) => one.doneAt === undefined))
  const done = $derived((items.value ?? []).filter((one) => one.doneAt !== undefined))
  /** Who marked each one, and when, from what changed lately. */
  const markedBy = $derived(
    new Map(
      changes
        .filter((one) => one.what === 'done' && one.latest)
        .map((one) => [one.id, { by: one.by, when: ago(one.at, roughNow()) }]),
    ),
  )
  const shopping = $derived(t.things.shopping.includes(name.toLowerCase()))

  type Line = { id: string; kind: 'title'; title: string; clear: boolean } | { id: string; kind: 'item'; item: Item; first: boolean; last: boolean }

  const lines = $derived.by(() => {
    const all: Line[] = []
    const group = (items: Item[], title: string | undefined, clear: boolean) => {
      if (items.length === 0) return
      if (title !== undefined) all.push({ id: title, kind: 'title', title, clear })
      items.forEach((item, at) => all.push({ id: item.id, kind: 'item', item, first: at === 0, last: at === items.length - 1 }))
    }
    group(open, narrow.current && !ready ? t.things.missing : undefined, false)
    group(done, ready ? t.things.doneTitle : shopping ? t.things.inCart : t.things.doneTitle, !ready && app.participates)
    return all
  })

  /** What was typed and not yet sent. */
  let typed = $state('')
  let opened = $state.raw<Item>()
  let adding = $state(false)
  let naming = $state(false)
  let removing = $state(false)
  let clearing = $state(false)
  let shown = $state(false)
  /** What was just cleared, while it can be undone. */
  let cleared = $state.raw<string[]>([])

  const language = $derived(tongueOf(t.language))

  async function add() {
    const written = splitMany(typed, language)
    if (written.length === 0) return
    const before = typed
    typed = ''
    const added = await doing.inTurn(before, async () => {
      for (const one of written) {
        const { title, quantity } = quantityOf(one)
        const item = { id: newId(), version: 0, kind: 'entry', title, list: name, everybody, ...(quantity && { data: { quantity } }) }
        await app.ask({ type: 'saveItem', item })
      }
    })
    if (!added && typed === '') typed = before
  }

  const mark = (item: Item, value: boolean) => void doing.inTurn([item.id, value], () => app.ask({ type: 'finishItem', id: item.id, done: value }))

  async function clear() {
    clearing = false
    const ids = done.map((one) => one.id)
    await doing.inTurn(ids, async () => {
      for (const id of ids) await app.ask({ type: 'removeItem', id })
      cleared = ids
    })
  }

  async function restore() {
    await doing.inTurn('restore', async () => {
      for (const id of cleared) await app.ask({ type: 'undoItem', id })
      cleared = []
    })
  }

  async function change(more: { to?: string; everybody?: boolean; remove?: boolean }) {
    if (!(await doing.inTurn(more, () => app.ask({ type: 'changeList', list: name, ...more })))) return
    if (more.remove) location.hash = LISTS
    else if (more.to) location.hash = `${LISTS}/${encodeURIComponent(more.to)}`
  }

  const menu = $derived([
    ...(narrow.current ? [{ name: t.things.changed, chosen: () => (shown = true) }] : []),
    ...(app.participates && !ready
      ? [
          { name: t.things.rename, chosen: () => (naming = true) },
          { name: everybody ? t.things.onlyMine : t.things.share, chosen: () => void change({ everybody: !everybody }) },
          { name: t.things.removeList, danger: true, chosen: () => (removing = true) },
        ]
      : []),
  ])

  const subtitle = $derived.by(() => {
    if (ready) return undefined
    if (!everybody) return t.things.yours
    if (names.others.length === 0) return undefined
    const last = changes[0]
    const by = last && !names.mine(last.by) ? t.things.lastBy(t.things.changes[last.what]('', last.title.toLocaleLowerCase(t.language)).trim(), ago(last.at, roughNow()).toLocaleLowerCase(t.language)) : ''
    return t.things.with(names.others) + by
  })

  const title = $derived(ready ? t.things.ready[ready] : name)
  /** What touching the words of a line does: a habit is marked today, the others open their form. */
  function touching(item: Item) {
    if (item.kind === 'task') return () => (location.hash = taskHref(item.id))
    if (!app.participates) return undefined
    return item.kind === 'habit' ? () => mark(item, !doneToday(item)) : () => (opened = item)
  }
</script>

{#snippet endOf(item: Item)}
  {#if item.kind === 'contact' && (item.data.phones as string[] | undefined)?.[0]}
    <a class="flex size-10 flex-none items-center justify-center rounded-full" href="tel:{(item.data.phones as string[])[0]}" aria-label={t.things.call(item.title)}><Icon name={more.phone} size={17} /></a>
  {:else if item.kind === 'bookmark' && textOf(item, 'address').startsWith('http')}
    <a class="flex size-10 flex-none items-center justify-center rounded-full text-muted" href={textOf(item, 'address')} target="_blank" rel="noreferrer" aria-label={t.things.openNamed(item.title)}><Icon name={more.arrowUpRight} /></a>
  {/if}
  {#if app.participates && item.doneAt === undefined && item.kind === 'bookmark'}
    <Button class="h-11 px-4" aria-label={t.things.readNamed(item.title)} onclick={() => mark(item, true)}>{t.things.read}</Button>
  {:else if app.participates && item.kind === 'upkeep' && item.doneAt === undefined}
    <Button class="h-11 px-4" aria-label={t.things.doneNamed(item.title)} onclick={() => mark(item, true)}>{t.things.doneButton}</Button>
  {:else if app.participates && item.kind === 'habit'}
    <IconButton icon="ellipsis" label={t.things.changeNamed(item.title)} onclick={() => (opened = item)} />
  {/if}
{/snippet}

{#snippet row(line: Line)}
  {#if line.kind === 'title'}
    <div class={['flex h-9 items-center px-2.5 max-mid:px-1', line.clear && 'max-mid:h-12 max-mid:pt-2']}>
      <h2 class="flex-1 text-13 font-medium text-muted">{line.title}</h2>
      {#if line.clear}<Button look="quiet" class="h-9 px-2.5 max-mid:h-11" onclick={() => (clearing = true)}>{t.things.clear}</Button>{/if}
    </div>
  {:else}
    {const item = $derived(line.item)}
    {const checked = $derived(item.kind === 'entry')}
    <Row
      view={describe(item, roughNow(), names.mine, markedBy.get(item.id))}
      edge={narrow.current && checked ? line : undefined}
      onopen={touching(item)}
      onmark={app.participates ? (value) => mark(item, value) : undefined}
    >
      {#snippet end()}{@render endOf(item)}{/snippet}
    </Row>
  {/if}
{/snippet}

{#snippet composer()}
  {#if app.participates}
    {#if ready}
      <Button class="flex h-13 w-full flex-none items-center justify-center gap-2" onclick={() => (adding = true)}>
        <Icon name="plus" />{t.things.kinds[ready].add}
      </Button>
    {:else}
      <Talk only ondictate={(said) => (typed = dictated(typed, said))} value={typed} onvalue={(value) => (typed = value)}>
        {#snippet children(mic, recording)}
          <form
            class={[
              'flex h-13 flex-none items-center gap-3 rounded-[18px] border border-outline bg-field pr-[3px] pl-4 focus-within:border-blue max-mid:h-15 max-mid:rounded-full max-mid:bg-card max-mid:pr-2',
              recording && 'hidden',
            ]}
            onsubmit={(event) => {
              event.preventDefault()
              void add()
            }}
          >
            <Icon name="plus" class="flex-none text-muted" />
            <input class="h-full min-w-0 flex-1 bg-transparent text-15 outline-none placeholder:text-muted max-mid:text-16" aria-label={t.things.composer(title)} placeholder={narrow.current ? t.things.composerShort : t.things.composerHint} autocomplete="off" bind:value={typed} />
            {#if typed.trim() === ''}
              {@render mic(true)}
            {:else}
              <IconButton icon="arrowUp" label={t.send} look="strong" type="submit" size={44} />
            {/if}
          </form>
        {/snippet}
      </Talk>
    {/if}
  {/if}
{/snippet}

<!-- On a wide screen the page has its own `main` around this. -->
<svelte:element this={narrow.current ? 'main' : 'div'} class="flex min-h-0 min-w-0 flex-1 flex-col max-mid:h-full mid:overflow-hidden mid:rounded-[24px] mid:surface">
  <header class="flex flex-none items-center gap-3 px-6 pt-5.5 pb-3.5 max-mid:px-4 max-mid:pt-3">
    {#if narrow.current}<IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} href={LISTS} />{/if}
    <div class="min-w-0 flex-1">
      <h1 class="truncate text-22 font-semibold mid:text-[26px] mid:leading-8">{title}</h1>
      {#if subtitle && !narrow.current}<p class="truncate text-13 text-muted">{subtitle}</p>{/if}
    </div>
    {#if menu.length > 0}<RowMenu label={t.things.listMenu} size={44} items={menu} />{/if}
  </header>
  <div class="flex min-h-0 flex-1 flex-col gap-2 px-3 max-mid:px-4">
    {#if items.failure ?? doing.failure}<Alert>{items.failure ?? doing.failure}</Alert>{/if}
    {#if subtitle && narrow.current}<p class="flex-none px-1 text-13 text-muted">{subtitle}</p>{/if}
    {#if shopping && narrow.current && !ready}<MenuCard list={name} {everybody} {rev} />{/if}
    {#if !narrow.current}<div class="flex-none px-3 pb-0.5">{@render composer()}</div>{/if}
    {#if cleared.length > 0}
      <p class="flex flex-none items-center gap-3 px-3" role="status">
        {t.things.clearedCount(cleared.length)}
        <Button look="quiet" class="h-11 px-2" onclick={() => void restore()}>{t.things.undo}</Button>
      </p>
    {/if}
    {#if items.value && items.value.length === 0}<p class="px-3 py-4 text-muted">{t.things.emptyList}</p>{/if}
    <WindowedList items={lines} label={title} gap={ready ? 10 : narrow.current ? 0 : 2} {row} />
    {#if narrow.current}<div class="flex-none pt-2 pb-[max(12px,env(safe-area-inset-bottom))]">{@render composer()}</div>{/if}
  </div>
</svelte:element>

{#if opened}
  <ItemForm kinds={[opened.kind as KindName]} item={opened} onclose={() => (opened = undefined)} />
{/if}
{#if adding}
  <ItemForm kinds={[kind]} onclose={() => (adding = false)} />
{/if}
{#if naming}
  <NameDialog
    title={t.things.rename}
    {name}
    onclose={() => (naming = false)}
    onsave={(to) => {
      naming = false
      if (to !== name) void change({ to })
    }}
  />
{/if}
{#if removing}
  <Confirm
    icon="trash"
    title={t.form.removeTitle(name)}
    text={t.things.removeListText}
    confirmLabel={t.form.removeConfirm(name)}
    onconfirm={() => {
      removing = false
      void change({ remove: true })
    }}
    oncancel={() => (removing = false)}
  />
{/if}
{#if clearing}
  <Confirm
    icon="trash"
    title={t.things.clearTitle(done.length)}
    text={t.things.clearText}
    confirmLabel={t.things.clear}
    onconfirm={() => void clear()}
    oncancel={() => (clearing = false)}
  />
{/if}
{#if shown}
  <Modal labelledby="changes-title" onclose={() => (shown = false)}>
    <div class="flex min-h-0 flex-col gap-2 overflow-y-auto p-4">
      <div class="flex items-center justify-end">
        <h2 class="sr-only" id="changes-title">{t.things.changed}</h2>
        <IconButton icon="x" label={t.close} size={44} onclick={() => (shown = false)} />
      </div>
      <Changes {changes} />
    </div>
  </Modal>
{/if}
