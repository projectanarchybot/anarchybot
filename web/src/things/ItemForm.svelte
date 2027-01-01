<script module lang="ts">
  /** What a new one begins with. */
  export type Start = { title?: string; data?: Record<string, unknown>; date?: string; list?: string; everybody?: boolean }
</script>

<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { Item, ItemInput } from '../lib/protocol'
  import { newId } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Confirm from '../ui/Confirm.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'
  import Segmented from '../ui/Segmented.svelte'
  import Select from '../ui/Select.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'
  import { askHelper } from './ask'
  import { CATEGORIES } from './categories'
  import { clockTime, today } from './dates'
  import { moneyOf } from './describe'
  import { SCREEN_KINDS, type FormField, type KindName, type ScreenKind } from './kinds'
  import { cents, homeCurrency, readNumber, typedAmount, typedNumber } from './money'

  type Props = {
    /** The kinds a new one may be, the first chosen. */
    kinds: KindName[]
    item?: Item
    start?: Start
    onclose: () => void
  }
  let { kinds, item, start = {}, onclose }: Props = $props()

  const app = useApp()
  const saving = new Asking()

  // What the dialog opened with, not what arrives while it is filled in.
  const opened = untrack(() => item)
  const given = untrack(() => start)
  let kind = $state<KindName>((opened?.kind as KindName | undefined) ?? untrack(() => kinds[0]!))
  const look = $derived<ScreenKind>(SCREEN_KINDS[kind])
  const words = $derived(t.things.kinds[kind])
  let title = $state(opened?.title ?? given.title ?? '')
  let day = $state(opened?.day ?? given.date ?? today())
  let insist = $state(opened?.insist ?? false)
  let ring = $state(opened?.ring !== undefined)
  let removing = $state(false)
  /** The time being added to those of a medicine. */
  let another = $state('')

  const data = { ...(opened?.data ?? given.data ?? {}) } as Record<string, unknown>
  let values = $state<Record<string, string>>(
    Object.fromEntries(
      Object.entries(data).map(([name, value]) => [
        name,
        name === 'amount' ? typedAmount(moneyOf({ data } as Item)!.cents) : typeof value === 'number' ? typedNumber(value) : Array.isArray(value) ? value.join(', ') : String(value),
      ]),
    ),
  )
  let times = $state<string[]>((data.times as string[] | undefined) ?? [])

  function valueOf(field: FormField): unknown {
    const typed = (values[field.name] ?? '').trim()
    if (field.type === 'times') return times.length > 0 ? times : null
    if (field.type === 'every') return typed || 'month'
    if (typed === '') return null
    if (field.type === 'money') {
      const amount = cents(typed)
      return amount === undefined ? null : { cents: amount, currency: moneyOf({ data } as Item)?.currency ?? homeCurrency() }
    }
    if (field.type === 'number') return readNumber(typed, t.language) ?? null
    if (field.type === 'texts') return typed.split(',').map((one) => one.trim()).filter(Boolean)
    return typed
  }

  async function save() {
    const fields = Object.fromEntries(look.fields.map((field) => [field.name, valueOf(field)]).filter(([, value]) => opened || value !== null))
    const dated = look.day !== undefined
    // Where a new spending came from is not asked: what was not said aloud was written.
    const came = kind === 'expense' && !opened && { from: (given.data?.from as string | undefined) ?? 'written' }
    const written: ItemInput = {
      title: title.trim(),
      data: { ...fields, ...came },
      ...(dated && day !== (opened?.day ?? '') && { date: day }),
      ...(look.insists && { insist }),
      ...(look.rings && ring !== (opened?.ring !== undefined) && { ring }),
    }
    const thing = opened
      ? { ...written, id: opened.id, version: opened.version }
      : { ...written, id: newId(), version: 0, kind, list: given.list, everybody: given.everybody }
    if (await saving.run(() => app.ask({ type: 'saveItem', item: thing }))) onclose()
  }

  async function act(question: Parameters<typeof app.ask>[0]) {
    if (await saving.run(() => app.ask(question))) onclose()
  }

  function addTime() {
    if (another && !times.includes(another)) times = [...times, another].sort()
    another = ''
  }

  function photo() {
    onclose()
    askHelper(app, t.things.photoRequest)
  }
</script>

{#snippet control(field: FormField)}
  <Field label={words.fields?.[field.name] ?? t.things.fields[field.name]}>
    {#snippet children(attributes)}
      {#if field.type === 'category'}
        <Select class="w-full" value={values[field.name] ?? ''} onchoose={(chosen) => (values[field.name] = chosen)} {...attributes}>
          <option value="">{t.things.noCategory}</option>
          {#each CATEGORIES as one (one)}<option value={t.things.categories[one]}>{t.things.categories[one]}</option>{/each}
          {#if values[field.name] && !CATEGORIES.some((one) => t.things.categories[one] === values[field.name])}
            <option value={values[field.name]}>{values[field.name]}</option>
          {/if}
        </Select>
      {:else}
        <input
          class="control h-12 max-mid:text-16"
          type={field.type === 'date' ? 'date' : 'text'}
          inputmode={field.type === 'money' || field.type === 'number' ? 'decimal' : undefined}
          required={field.needed}
          autocomplete="off"
          {...attributes}
          bind:value={() => values[field.name] ?? '', (typed) => (values[field.name] = typed)}
        />
      {/if}
    {/snippet}
  </Field>
{/snippet}

{#snippet when()}
  <Field label={look.day === 'due' ? t.things.due : t.things.when}>
    {#snippet children(attributes)}
      <input type="date" class="control h-12 max-mid:text-16" {...attributes} bind:value={day} />
    {/snippet}
  </Field>
{/snippet}

{#snippet extra()}
  <div class="flex gap-2">
    <Button look="quiet" class="h-10 px-2" onclick={() => (removing = true)}>{t.remove}</Button>
    {#if opened && kind === 'bill' && opened.doneAt === undefined}
      <Button look="quiet" class="h-10 px-2" onclick={() => void act({ type: 'finishItem', id: opened.id, done: true })}>{t.things.markPaid}</Button>
    {/if}
  </div>
{/snippet}

<Dialog
  title={opened ? words.change : words.add}
  submitLabel={t.things.keep}
  busy={saving.busy}
  {onclose}
  onsubmit={() => title.trim() !== '' && void save()}
  aside={opened ? extra : undefined}
>
  <div class="flex flex-col gap-3.5">
    {#if saving.failure}<Alert>{saving.failure}</Alert>{/if}
    {#if !opened && kinds.length > 1}
      <Segmented label={t.things.which} fill options={kinds.map((one) => ({ value: one, label: t.things.kinds[one].name }))} bind:value={kind} />
    {/if}
    {#if look.fields[0]?.type === 'money' && look.day}
      <div class="grid grid-cols-2 gap-2.5">{@render control(look.fields[0])}{@render when()}</div>
    {/if}
    <Field label={words.title}>
      {#snippet children(attributes)}
        <input class="control h-12 max-mid:text-16" autocomplete="off" required maxlength="200" data-autofocus {...attributes} bind:value={title} />
      {/snippet}
    </Field>
    {#each look.fields as field, at (field.name)}
      {#if field.type === 'times'}
        <div class="flex flex-wrap items-center gap-2" role="group" aria-label={t.things.fields.times}>
          {#each times as time (time)}
            <button type="button" class="h-10 rounded-full bg-blue-soft px-2.5 text-12 font-medium text-blue-ink tabular-nums" aria-label={t.things.dropTime(clockTime(time))} onclick={() => (times = times.filter((one) => one !== time))}>
              {clockTime(time)}
            </button>
          {/each}
          <input type="time" class="control h-10 w-32 px-3 max-mid:text-16" aria-label={t.things.newTime} bind:value={another} onchange={addTime} />
          <IconButton icon="plus" label={t.things.addTime} look="field" onclick={addTime} />
        </div>
      {:else if field.type === 'every'}
        <Segmented
          label={t.things.fields.every}
          fill
          options={[{ value: 'month', label: t.things.monthly }, { value: 'year', label: t.things.yearly }]}
          bind:value={() => values.every || 'month', (chosen) => (values.every = chosen)}
        />
      {:else if !(at === 0 && field.type === 'money' && look.day)}
        {@render control(field)}
      {/if}
    {/each}
    {#if look.day && look.fields[0]?.type !== 'money'}{@render when()}{/if}
    {#if look.insists}
      <SwitchLine name={t.things.insist} help={t.things.insistHelp} get={() => insist} set={(on) => (insist = on)} />
    {/if}
    {#if look.rings && app.workspace?.calls}
      <SwitchLine name={t.things.ringMe} help={t.things.ringMeHelp} get={() => ring} set={(on) => (ring = on)} />
    {/if}
    {#if kind === 'expense' && !opened}
      <Button class="flex h-11 w-full items-center justify-center gap-2" onclick={photo}>
        <Icon name={more.camera} />{t.things.usePhoto}
      </Button>
    {/if}
  </div>
</Dialog>

{#if removing && opened}
  <Confirm
    icon="trash"
    title={t.form.removeTitle(opened.title)}
    text={t.things.removeText}
    confirmLabel={t.form.removeConfirm(opened.title)}
    onconfirm={() => {
      removing = false
      void act({ type: 'removeItem', id: opened.id })
    }}
    oncancel={() => (removing = false)}
  />
{/if}
