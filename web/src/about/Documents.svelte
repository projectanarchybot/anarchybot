<script lang="ts">
  import { SvelteMap } from 'svelte/reactivity'
  import { narrow, useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { fileSize } from '../lib/format'
  import { longDay } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { Item, KeptFile } from '../lib/protocol'
  import { dayStart, daysUntil } from '../things/dates'
  import type { RowView } from '../things/describe'
  import Row from '../things/Row.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'

  type Props = {
    items: Item[]
    /** The file of each document that has one. */
    files: Map<string, KeptFile>
    /** Shown as what a search found, without the title and the button of the part. */
    searched: boolean
  }
  let { items, files, searched }: Props = $props()

  const app = useApp()
  const doing = new Asking()
  const now = Date.now()
  let input = $state<HTMLInputElement>()
  /** The numbers being shown. They are hidden again when the person looks away or leaves. */
  const shown = new SvelteMap<string, string>()

  /** Opens the chooser of files of the system. */
  export const choose = (): void => input?.click()

  async function keep(chosen: File[]) {
    for (const file of chosen) await doing.run(() => app.keepFile(file))
  }

  function reveal(id: string) {
    if (shown.delete(id)) return
    void doing.run(async () => shown.set(id, await app.ask({ type: 'revealItemField', id, field: 'number' })))
  }

  const ending = (item: Item): string | undefined => (item.data.number as { ends: string } | undefined)?.ends

  const kindOf = ({ extension, kind }: KeptFile): string =>
    extension === 'pdf' ? 'PDF' : kind === 'image' ? t.about.image : kind === 'text' ? t.about.textFile : t.about.file

  function lookOf(numbered: boolean, expires: string | undefined): RowView['lead'] {
    if (numbered) return { icon: more.contact, tone: 'blue' }
    return expires ? { icon: 'calendarClock', tone: 'violet' } : { icon: more.fileText, tone: 'green' }
  }

  function viewOf(item: Item): RowView {
    const end = ending(item)
    const expires = item.data.expires as string | undefined
    const file = files.get(item.id)
    const number = shown.get(item.id)
    const said = [
      number !== undefined ? t.about.numberIs(number) : end !== undefined ? t.about.numberEnds(end) : undefined,
      expires ? (daysUntil(expires, now) < 0 ? t.about.expired : t.about.expires)(longDay(dayStart(expires))) : undefined,
      end === undefined && !expires && file ? `${kindOf(file)}, ${fileSize(file.bytes)}` : undefined,
    ]
    return { lead: lookOf(end !== undefined, expires), title: item.title, sub: said.filter(Boolean).join('. ') || undefined }
  }
</script>

<svelte:document onvisibilitychange={() => document.hidden && shown.clear()} />

<section class="flex flex-none flex-col gap-3 mid:aside-card mid:max-w-105">
  {#if !searched && !narrow.current}
    <div class="flex items-center gap-3">
      <IconTile icon="folder" tone="yellow" />
      <h2 class="min-w-0 flex-1 text-16 font-semibold">{t.about.documents}</h2>
      <Button class="flex h-11 items-center gap-2 px-4.5" aria-label={t.about.keepDocument} onclick={choose}><Icon name="plus" size={16} />{t.about.keep}</Button>
    </div>
  {/if}
  <input
    class="hidden"
    type="file"
    multiple
    bind:this={input}
    onchange={(event) => {
      void keep([...(event.currentTarget.files ?? [])])
      event.currentTarget.value = ''
    }}
  />
  {#if doing.failure}<Alert>{doing.failure}</Alert>{/if}
  {#if doing.busy}<p class="text-13 text-muted" role="status">{t.about.keeping}</p>{/if}
  {#if items.length === 0}<p class="text-muted">{t.about.noDocuments}</p>{/if}
  {#each items as item (item.id)}
    {const file = $derived(files.get(item.id))}
    <Row view={viewOf(item)} href={file && `/documents/${item.id}`} card={narrow.current}>
      {#snippet end()}
        {#if ending(item) !== undefined}
          <IconButton icon={more.eye} label={t.about.showNumber(item.title)} look="muted" size={44} pressed={shown.has(item.id)} onclick={() => reveal(item.id)} />
        {:else if file}
          <span class="flex size-11 flex-none items-center justify-center text-muted" aria-hidden="true"><Icon name={more.chevronRight} /></span>
        {/if}
      {/snippet}
    </Row>
  {/each}
</section>
