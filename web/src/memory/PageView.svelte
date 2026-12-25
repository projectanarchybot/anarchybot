<script lang="ts">
  import type { Snippet } from 'svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { now } from '../lib/clock.svelte'
  import { latest } from '../lib/latest.svelte'
  import { parsePage } from '../lib/markdown'
  import type { PageListing } from '../lib/protocol'
  import { conversationHref, MEMORY, NEW_PAGE_ID, pageHref } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Markdown from '../ui/Markdown.svelte'
  import { changedBy } from '../lib/author'
  import PageEditor from './PageEditor.svelte'
  import PageLink from './PageLink.svelte'
  import { pagesByTitle } from './titles'
  import Versions from './Versions.svelte'
  import { more } from '../ui/moreIcons'

  type Props = {
    /** `NEW_PAGE_ID` for the form of a new one. */
    id: string
    suggestedTitle?: string
    pages: PageListing[]
    /** Changes when the page is to be asked for again. */
    revision: string
    /** Beside the page. */
    proposals: Snippet
  }
  let { id, suggestedTitle, pages, revision, proposals }: Props = $props()

  const app = useApp()
  const isNew = $derived(id === NEW_PAGE_ID)

  const asked = latest(() => {
    const which = isNew ? undefined : id
    void revision
    return which === undefined ? undefined : () => app.ask({ type: 'memoryPage', id: which })
  })
  const page = $derived(asked.value)

  let editing = $state(false)
  let listing = $state(false)

  const titles = $derived(pagesByTitle(pages))
  const folders = $derived([...new Set(pages.map((one) => one.folder).filter(Boolean))])
  const blocks = $derived(parsePage(page?.text ?? ''))

  function saved(which: string) {
    if (isNew) location.replace(pageHref(which))
    else editing = false
  }

  function cancel() {
    if (isNew) location.hash = MEMORY
    else editing = false
  }
</script>

{#snippet wiki(title: string)}<PageLink {title} {titles} />{/snippet}

<!-- With little room, what goes beside the page goes under it, and the two scroll as one. -->
<div class="flex min-h-0 min-w-0 flex-1 flex-col gap-3 overflow-y-auto wide:flex-row wide:overflow-hidden">
  <main class="flex min-w-0 flex-none flex-col max-mid:px-4 mid:rounded-[24px] mid:surface wide:min-h-0 wide:flex-1">
    {#if page && !editing && !isNew}
      <header class="flex flex-none items-start gap-2 pt-6 pb-4 max-mid:pt-2 mid:px-7">
        {#if narrow.current}<IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} href={MEMORY} />{/if}
        <div class="min-w-0 flex-1">
          <h1 class="text-22 font-semibold [overflow-wrap:anywhere] max-mid:text-18">{page.title}</h1>
          <p class="text-13 text-muted">{t.memoryPage.changedBy(...changedBy(app, page.agentId, page.at, now()))}</p>
        </div>
        <IconButton icon={more.history} label={t.memoryPage.history} look="outline" onclick={() => (listing = true)} />
        {#if app.participates}
          <!-- A phone has no room for the word beside the title. -->
          {#if narrow.current}
            <IconButton icon="squarePen" label={t.memoryPage.edit} look="outline" onclick={() => (editing = true)} />
          {:else}
            <Button onclick={() => (editing = true)}>{t.memoryPage.edit}</Button>
          {/if}
        {/if}
      </header>
    {/if}
    <div class="flex min-h-0 flex-1 flex-col gap-6 pb-6 mid:px-7 wide:overflow-y-auto">
      {#if asked.failure}<Alert class="mt-6">{asked.failure}</Alert>{/if}
      {#if isNew || (editing && page)}
        <div class="flex min-h-0 flex-1 flex-col pt-6 max-mid:pt-2">
          <PageEditor page={isNew ? undefined : page} {suggestedTitle} {titles} {folders} onsaved={saved} oncancel={cancel} />
        </div>
      {:else if page}
        <div class="page"><Markdown {blocks} {wiki} /></div>
        {#if page.conversation}
          <p class="mt-auto flex flex-none items-center gap-3 rounded-2xl bg-field px-4 py-3">
            <Icon name={more.messages} size={18} class="text-muted" />
            <span class="min-w-0 flex-1">{page.sourceTaken ? t.said.fromTaken : t.memoryPage.cameFrom(page.conversation.title)}</span>
            <a class="flex-none px-2 font-medium" href={conversationHref(page.conversation.id)}>{t.memoryPage.openIt}</a>
          </p>
        {/if}
      {/if}
    </div>
  </main>
  <div class="flex flex-none flex-col gap-3 max-mid:px-4 max-mid:pb-4 wide:w-70 wide:overflow-y-auto">
    {@render proposals()}
    {#if page && !isNew && page.mentions.length > 0}
      <section class="card flex-none gap-2! p-4!">
        <h2 class="font-semibold">{t.memoryPage.mentionedIn}</h2>
        <ul class="flex flex-col">
          {#each page.mentions as mention (mention.id)}
            <li>
              <a class="flex min-h-10 items-center gap-2.5" href={pageHref(mention.id)}>
                <Icon name={more.fileText} size={16} class="text-muted" />{mention.title}
              </a>
            </li>
          {/each}
        </ul>
      </section>
    {/if}
  </div>
</div>

{#if listing && page}<Versions {page} onclose={() => (listing = false)} />{/if}

<style>
  /* A page is read as a document: its sections are drawn larger than those of an answer. */
  .page :global(:is(h3, h4)) {
    margin-top: 8px;
    font-size: calc(18px * var(--letters, 1));
    line-height: 24px;
  }
</style>
