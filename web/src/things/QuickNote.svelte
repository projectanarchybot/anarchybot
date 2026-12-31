<script lang="ts">
  import { tongueOf } from '../lib/tongue'
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import type { ItemInput } from '../lib/protocol'
  import { newId } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import Icon from '../ui/Icon.svelte'
  import { askHelper } from './ask'
  import { dayLabel, today } from './dates'
  import { written as writtenMoney } from './describe'
  import ItemForm from './ItemForm.svelte'
  import Talk from '../voice/Talk.svelte'
  import { dictated } from '../voice/talking'
  import { lookOf, type KindName } from './kinds'
  import { understand, type Understood } from './understand'

  const app = useApp()
  const saving = new Asking()

  let typed = $state('')
  /** Whether what is in the field was said, at least in part. */
  let spoken = $state(false)
  /** The form that changes what was understood. */
  let changing = $state(false)

  const lists = latest(() => () => app.ask({ type: 'itemLists' }))
  const named = $derived((lists.value ?? []).filter((one) => one.kind === 'entry' || one.kind === 'list'))
  const read = $derived(
    typed.trim() === ''
      ? undefined
      : understand(typed, tongueOf(t.language), new Date(roughNow()), named.map((one) => one.list)),
  )

  /** The list the entries go to: the one named, or the one for shopping. */
  const listFor = (entry: Extract<Understood, { kind: 'entry' }>) =>
    entry.list ?? named.find((one) => t.things.shopping.includes(one.list.toLowerCase()))?.list ?? t.things.shoppingList

  function thingsOf(one: Understood): ItemInput[] {
    const base = () => ({ id: newId(), version: 0, kind: one.kind })
    if (one.kind === 'entry') {
      const list = listFor(one)
      const everybody = named.find((other) => other.list === list)?.everybody ?? true
      return one.titles.map((title) => ({ ...base(), title, list, everybody }))
    }
    const date = one.day
    if (one.kind === 'reminder') return [{ ...base(), title: one.title, ...(date && { date }) }]
    const data = {
      amount: { cents: one.cents, currency: one.currency },
      ...(one.kind === 'expense' && { from: spoken ? 'voice' : 'written' }),
      ...(one.kind === 'expense' && one.category && { category: t.things.categories[one.category] }),
    }
    return [{ ...base(), title: one.title, data, ...(date && { date }) }]
  }

  const line = $derived.by(() => {
    if (!read) return undefined
    if (read.kind === 'entry') return { title: read.titles.join(', '), sub: `${t.things.kinds.entry.name}, ${listFor(read)}` }
    const name = t.things.kinds[read.kind].name
    const when = read.day ? dayLabel(read.day, roughNow()).toLocaleLowerCase(t.language) : t.things.noDate
    if (read.kind === 'reminder') return { title: read.title, sub: `${name}, ${when}` }
    const category = read.category ? t.things.categories[read.category] : undefined
    return { title: `${read.title}, ${writtenMoney(read)}`, sub: [name, when, category].filter(Boolean).join(', ') }
  })

  const close = () => (app.noting = false)

  async function save() {
    if (!read) return
    const things = thingsOf(read)
    const saved = await saving.run(async () => {
      for (const item of things) await app.ask({ type: 'saveItem', item })
    })
    if (saved) close()
  }

  const startOfChange = $derived.by(() => {
    if (!read) return { kinds: ['reminder'] as KindName[], start: {} }
    const [first] = thingsOf(read)
    return {
      kinds: [read.kind === 'entry' ? 'entry' : read.kind] as KindName[],
      start: { title: first!.title, data: first!.data, date: first!.date ?? today(), list: first!.list, everybody: first!.everybody },
    }
  })

  function photo() {
    close()
    askHelper(app, t.things.photoRequest)
  }
</script>

{#if changing}
  <ItemForm kinds={startOfChange.kinds} start={startOfChange.start} onclose={close} />
{:else}
  {#snippet camera()}
    <IconButton icon={more.camera} label={t.things.usePhoto} size={48} look="field" onclick={photo} />
  {/snippet}
  <Dialog aside={narrow.current ? camera : undefined} title={t.things.note} submitLabel={t.things.keep} busy={saving.busy} onclose={close} onsubmit={() => void save()}>
    <div class="flex flex-col gap-3">
      {#if saving.failure}<Alert>{saving.failure}</Alert>{/if}
      <Talk
        only
        ondictate={(said) => {
          typed = dictated(typed, said)
          spoken = true
        }}
        value={typed}
        onvalue={(value) => (typed = value)}
      >
        {#snippet children(mic, recording)}
          <div class={['relative', recording && 'hidden']}>
            <input class={['control h-14 w-full text-16', app.voice && 'pr-12']} aria-label={t.things.note} autocomplete="off" data-autofocus bind:value={typed} oninput={() => typed === '' && (spoken = false)} />
            <span class="absolute inset-y-0 right-[3px] flex items-center">{@render mic(true)}</span>
          </div>
        {/snippet}
      </Talk>
      <div aria-live="polite">
        {#if line && read}
          {const kind = $derived(read.kind)}
          <button type="button" class="flex min-h-15 w-full items-center gap-3 rounded-[18px] bg-field px-3.5 text-left" aria-label={t.things.changeNamed(`${line.title}, ${line.sub}`)} onclick={() => (changing = true)}>
            <IconTile {...lookOf(kind)} />
            <span class="flex min-w-0 flex-1 flex-col">
              <span class="truncate font-semibold">{line.title}</span>
              <span class="truncate text-13 text-muted">{line.sub}</span>
            </span>
            <Icon name="chevronDown" class="flex-none text-muted" />
          </button>
        {/if}
      </div>
      {#if !narrow.current}<p class="text-13 text-muted">{t.things.noteHint}</p>{/if}
    </div>
  </Dialog>
{/if}
