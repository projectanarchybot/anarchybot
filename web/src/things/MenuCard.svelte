<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import { everyItem } from '../lib/everyItem'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import { newId } from '../lib/route'
  import { remembered } from '../lib/storage'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import { missingFor } from './menu'

  /** The list of shopping, and whether it is everybody's. */
  type Props = { list: string; everybody: boolean; rev: number | undefined }
  let { list, everybody, rev }: Props = $props()

  const DISMISSED = 'anarchy.menu'

  const app = useApp()
  const adding = new Asking()

  const meals = latest(() => {
    void rev
    return () => everyItem(app, { kind: 'meal', done: false })
  })
  const shopping = latest(() => {
    void rev
    const of = list
    return () => everyItem(app, { kind: 'entry', list: of })
  })

  const missing = $derived(meals.value && shopping.value ? missingFor(meals.value, shopping.value, roughNow()) : [])
  /** What was put off stays so until the menu asks for something else. */
  let dismissed = $state(remembered.read(DISMISSED))
  const asked = $derived(missing.join(',').toLocaleLowerCase())
  const author = $derived(app.workspace?.agents.find((one) => one.name === meals.value?.[0]?.madeBy))
  const sentence = $derived(
    missing.length > 0
      ? `${new Intl.ListFormat(t.language, { type: 'conjunction' }).format(missing.map((one, at) => (at === 0 ? one : one.toLocaleLowerCase(t.language))))}.`
      : '',
  )

  function putOff() {
    dismissed = asked
    remembered.write(DISMISSED, asked)
  }

  const add = () =>
    void adding.run(async () => {
      for (const title of missing) await app.ask({ type: 'saveItem', item: { id: newId(), version: 0, kind: 'entry', title, list, everybody } })
    })
</script>

{#if missing.length > 0 && asked !== dismissed}
  <section class="flex flex-none flex-col gap-3 rounded-[24px] surface p-5" aria-label={t.things.menuSuggestion}>
    <div class="flex items-center gap-3">
      {#if author}<Bot agent={author} size={44} state="done" still />{/if}
      <div class="min-w-0 flex-1">
        <h2 class="text-16 font-semibold">{t.things.missingForMenu}</h2>
        <p class="text-13 text-muted">{author ? t.things.comparedBy(author.name) : t.things.comparedWeek}</p>
      </div>
    </div>
    {#if adding.failure}<Alert>{adding.failure}</Alert>{/if}
    <p class="text-15 leading-[22px]">{sentence}</p>
    {#if app.participates}
      <div class="flex gap-2">
        <Button class="h-11 flex-1" onclick={putOff}>{t.voice.notNow}</Button>
        <Button look="strong" class="h-11 flex-1" onclick={add}>{t.things.addToList}</Button>
      </div>
    {/if}
  </section>
{/if}
