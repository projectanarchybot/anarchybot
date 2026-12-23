<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import { everyItem } from '../lib/everyItem'
  import { dateOf, timeOfDay, weekdayName } from '../lib/format'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import type { Item, Workspace } from '../lib/protocol'
  import { APPS } from '../lib/route'
  import SectionPage from '../SectionPage.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Examples from '../ui/Examples.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import Modal from '../ui/Modal.svelte'
  import { more } from '../ui/moreIcons'
  import { askHelper, helperOf } from './ask'
  import { dayLabel, daysUntil } from './dates'
  import { textOf } from './describe'
  import { dosesOf, heightOf, valueOf, weekOf, type Week } from './health'
  import ItemForm, { type Start } from './ItemForm.svelte'
  import type { KindName } from './kinds'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const doing = new Asking()

  const rev = $derived(workspace.itemsRev)
  const medicines = latest(() => {
    void rev
    return () => everyItem(app, { kind: 'medicine' })
  })
  const appointments = latest(() => {
    void rev
    return () => everyItem(app, { kind: 'appointment', done: false })
  })
  const health = latest(() => {
    void rev
    return () => everyItem(app, { kind: 'health' })
  })

  const day = $derived(dateOf(roughNow()))
  const doses = $derived(
    (medicines.value ?? []).flatMap((medicine) => {
      const times = dosesOf(medicine, day)
      return times.length > 0 && (medicine.doneAt === undefined || dateOf(medicine.doneAt) === day) ? [{ medicine, times }] : []
    }),
  )
  const next = $derived((appointments.value ?? []).find((one) => one.day !== undefined && daysUntil(one.day, roughNow()) >= 0))
  const week = $derived(weekOf(health.value ?? [], roughNow()))
  const felt = $derived(
    (health.value ?? [])
      .filter((one) => typeof one.data.value !== 'number')
      .toSorted((a, b) => (b.day ?? '').localeCompare(a.day ?? ''))
      .slice(0, 4),
  )
  const nothing = $derived(medicines.value?.length === 0 && appointments.value?.length === 0 && health.value?.length === 0)
  const helper = $derived(helperOf(app))

  let writing = $state.raw<{ kinds: KindName[]; item?: Item; start?: Start }>()
  let readings = $state(false)

  const kinds: KindName[] = ['medicine', 'appointment', 'health']
  const add = (first: KindName = 'medicine', start?: Start) => (writing = { kinds: [first, ...kinds.filter((one) => one !== first)], start })
  const open = (item: Item) => app.participates && (writing = { kinds: [item.kind as KindName], item })

  const take = (medicine: Item, time: string, done: boolean) => void doing.run(() => app.ask({ type: 'finishItem', id: medicine.id, done, at: time }))

  const about = (medicine: Item) => {
    const until = medicine.data.until as string | undefined
    const often = until ? t.things.untilDay(dayLabel(until, roughNow())) : t.things.everyDay
    return narrow.current ? textOf(medicine, 'dose') : [textOf(medicine, 'dose'), often].filter(Boolean).join(', ')
  }

  const hour = (item: Item) => (item.dueAt === undefined ? '' : `, ${timeOfDay(item.dueAt)}`)
  const when = (item: Item) => `${dayLabel(item.day!, roughNow())}${hour(item)}`
  const pressure = (of: Week) => /press/i.test(of.measure)
  const lastWhen = (of: Week) => {
    const at = of.last.dueAt
    const said = dayLabel(of.last.day!, roughNow()).toLocaleLowerCase(t.language)
    return at !== undefined && new Date(at).getHours() < 12 ? `${said} ${t.things.early}` : said
  }
  const summary = (of: Week) => t.things.between(of.lowest, of.highest, pressure(of), of.last.title, lastWhen(of))
  const dayShort = (at: number, isToday: boolean) => (isToday ? t.things.today : weekdayName(at).slice(0, 3))
</script>

{#snippet chip(medicine: Item, dose: { time: string; taken: boolean })}
  <button
    type="button"
    class={['flex h-11 items-center gap-2 rounded-full px-3.5 font-medium tabular-nums', dose.taken ? 'bg-green-soft text-green-ink' : 'border border-outline']}
    aria-pressed={dose.taken}
    aria-label={t.things.doseNamed(medicine.title, dose.time)}
    disabled={!app.participates}
    onclick={() => take(medicine, dose.time, !dose.taken)}
  >
    {#if dose.taken}<Icon name="check" size={16} />{/if}{dose.time}
  </button>
{/snippet}

{#snippet medicinesList()}
  <section class="flex flex-col gap-0.5">
    <h2 class="flex h-8 items-center text-16 font-semibold max-mid:text-13 max-mid:font-medium max-mid:text-muted">{t.things.todayMedicines}</h2>
    <ul class="max-mid:rounded-[22px] max-mid:surface max-mid:px-4 max-mid:py-1">
      {#each doses as { medicine, times } (medicine.id)}
        <li class="flex min-h-16 items-center gap-3.5 max-mid:gap-2.5">
          {#if !narrow.current}<IconTile icon={more.pill} tone="red" size={40} />{/if}
          <button type="button" class="flex min-h-11 min-w-0 flex-1 flex-col justify-center text-left" onclick={() => open(medicine)}>
            <span class="truncate text-15 font-semibold">{medicine.title}</span>
            <span class="truncate text-13 text-muted">{about(medicine)}</span>
          </button>
          {#each times as dose (dose.time)}{@render chip(medicine, dose)}{/each}
        </li>
      {/each}
    </ul>
  </section>
{/snippet}

{#snippet chart(of: Week)}
  <ul class="flex h-38 items-end gap-2.5" aria-label={t.things.lastDays(of.measure)}>
    {#each of.days as one, at (one.day)}
      {const isToday = $derived(at === 6)}
      <li class="flex flex-1 flex-col items-center gap-1.5">
        {#if one.reading}
          <button type="button" class="flex flex-col items-center gap-1.5" aria-label={`${dayShort(one.at, isToday)}: ${one.reading.title}`} onclick={() => open(one.reading!)}>
            <span class={['text-13 tabular-nums', isToday ? 'font-semibold' : 'text-muted']}>{valueOf(one.reading)}</span>
            <span class={['size-4 rounded-full', isToday ? 'bg-blue' : 'bg-outline']}></span>
          </button>
          <span style:height="{heightOf(one.reading, of)}px"></span>
        {/if}
        <span class="text-13 text-muted">{dayShort(one.at, isToday)}</span>
      </li>
    {/each}
  </ul>
{/snippet}

{#snippet measure()}
  {#if week}
    {const of = $derived(week)}
    <section class="flex flex-col gap-2">
      {#if narrow.current}
        <h2 class="text-13 font-medium text-muted">{t.things.measureName(of.measure)}</h2>
        <button type="button" class="flex min-h-18 items-center gap-3 rounded-[22px] surface px-4 text-left" onclick={() => (readings = true)}>
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="text-16 font-medium">{of.last.title}</span>
            <span class="text-13 text-muted">{t.things.lastAndRange(lastWhen(of), of.lowest, of.highest)}</span>
          </span>
          <Icon name={more.chevronRight} class="flex-none text-muted" />
        </button>
      {:else}
        <h2 class="text-16 font-semibold">{t.things.lastDays(of.measure)}</h2>
        <p class="text-muted">{summary(of)}</p>
        {@render chart(of)}
      {/if}
    </section>
  {/if}
{/snippet}

{#snippet feelings()}
  {#if felt.length > 0}
    <section class="flex flex-col">
      <h2 class="flex h-8 items-center text-16 font-semibold max-mid:text-13 max-mid:font-medium max-mid:text-muted">{t.things.felt}</h2>
      <ul class="max-mid:rounded-[22px] max-mid:surface max-mid:px-4 max-mid:py-1">
        {#each felt as one (one.id)}
          <li>
            <button type="button" class="flex min-h-11 w-full items-center gap-3 text-left max-mid:min-h-16" onclick={() => open(one)}>
              {#if !narrow.current}<Icon name={more.notebookPen} class="flex-none text-muted" />{/if}
              <span class="flex min-w-0 flex-1 flex-col mid:flex-row mid:items-center mid:gap-3">
                <span class="min-w-0 flex-1 truncate max-mid:text-16">{one.title}</span>
                <span class="text-13 text-muted">{one.day ? dayLabel(one.day, roughNow()) : ''}</span>
              </span>
            </button>
          </li>
        {/each}
      </ul>
    </section>
  {/if}
{/snippet}

{#snippet appointment()}
  {#if next}
    {const one = $derived(next)}
    {#if narrow.current}
      <section class="flex flex-col gap-2">
        <h2 class="text-13 font-medium text-muted">{t.things.nextVisit}</h2>
        <button type="button" class="flex min-h-18 items-center gap-3 rounded-[22px] surface px-4 text-left" onclick={() => open(one)}>
          <IconTile icon="calendar" tone="red" size={40} />
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="truncate text-16 font-medium">{one.title}</span>
            <span class="truncate text-13 text-muted">{[when(one), textOf(one, 'bring')].filter(Boolean).join('. ')}</span>
          </span>
        </button>
      </section>
    {:else}
      <section class="flex flex-none flex-col gap-3 rounded-[24px] surface p-5">
        <h2 class="text-16 font-semibold">{t.things.nextVisit}</h2>
        <button type="button" class="self-start text-20 font-semibold" onclick={() => open(one)}>{one.title}</button>
        <p class="text-muted">{[when(one), textOf(one, 'where')].filter(Boolean).join('. ')}</p>
        {#if textOf(one, 'bring')}<p>{textOf(one, 'bring')}</p>{/if}
      </section>
    {/if}
  {/if}
{/snippet}

{#snippet doctor()}
  {#if app.participates && !nothing}
    {#if narrow.current}
      <Button class="h-12 w-full flex-none" onclick={() => askHelper(app, t.things.doctorRequest)}>{t.things.prepareForDoctor}</Button>
    {:else}
      <section class="flex flex-none flex-col gap-3 rounded-[24px] surface p-5">
        <h2 class="text-16 font-semibold">{t.things.forDoctor}</h2>
        <p>{t.things.forDoctorText}</p>
        <Button class="h-11 w-full" onclick={() => askHelper(app, t.things.doctorRequest)}>{t.things.prepare}</Button>
      </section>
    {/if}
  {/if}
{/snippet}

{#snippet actions()}
  {#if app.participates}
    {#if narrow.current}
      <IconButton icon="plus" label={t.things.note} size={44} look="strong" onclick={() => add()} />
    {:else}
      <Button look="strong" class="flex h-11 items-center gap-2 px-4.5" onclick={() => add()}><Icon name="plus" size={16} />{t.things.note}</Button>
    {/if}
  {/if}
{/snippet}

<SectionPage app="saude" back={narrow.current ? APPS : undefined} aside={actions} close>
  <div class="flex flex-col gap-6.5 max-mid:gap-3">
    {#if medicines.failure ?? health.failure ?? doing.failure}<Alert>{medicines.failure ?? health.failure ?? doing.failure}</Alert>{/if}
    {#if nothing && app.participates && helper}
      <Examples
        label={t.things.examplesTitle}
        examples={t.things.healthExamples.map((one) => ({ key: one.name, agent: helper, name: one.name, detail: one.detail }))}
        onuse={(key) => {
          const one = t.things.healthExamples.find((example) => example.name === key)!
          add(one.kind, { title: one.kind === 'health' ? '' : one.name })
        }}
      />
    {/if}
    {#if doses.length > 0}{@render medicinesList()}{/if}
    {#if narrow.current}{@render appointment()}{/if}
    {@render measure()}
    {@render feelings()}
    {#if narrow.current}
      {@render doctor()}
      <p class="text-13 text-muted">{t.things.notDiagnosis}</p>
    {/if}
  </div>
</SectionPage>

{#if !narrow.current}
  <aside class="flex w-80 flex-none flex-col gap-3 overflow-y-auto wide:w-104" aria-label={t.things.aside}>
    {@render appointment()}
    {@render doctor()}
    <p class="px-5 text-13 text-muted">{t.things.notDiagnosis}</p>
  </aside>
{/if}

{#if readings && week}
  {const of = $derived(week)}
  <Modal labelledby="readings-title" onclose={() => (readings = false)}>
    <div class="flex min-h-0 flex-col gap-3 overflow-y-auto p-5">
      <div class="flex items-center gap-2">
        <h2 class="min-w-0 flex-1 text-18 font-semibold" id="readings-title">{t.things.lastDays(of.measure)}</h2>
        <IconButton icon="x" label={t.close} size={44} onclick={() => (readings = false)} />
      </div>
      <p class="text-muted">{summary(of)}</p>
      {@render chart(of)}
    </div>
  </Modal>
{/if}

{#if writing}
  <ItemForm kinds={writing.kinds} item={writing.item} start={writing.start} onclose={() => (writing = undefined)} />
{/if}
