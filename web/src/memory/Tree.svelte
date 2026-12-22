<script lang="ts">
  import type { Snippet } from 'svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { latest } from '../lib/latest.svelte'
  import type { Memory } from '../lib/protocol'
  import { notesHref, pageHref } from '../lib/route'
  import { t } from '../lib/page-texts'
  import AgentBadge from '../ui/AgentBadge.svelte'
  import Alert from '../ui/Alert.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'

  /** Long enough not to ask at every letter of a word being typed. */
  const PAUSE_MS = 80

  type Props = {
    memory: Memory
    /** The page on the screen. */
    selected?: string
    /** Whose notes are on the screen. */
    notesOf?: string
    /** Between the search and the pages. */
    between?: Snippet
  }
  let { memory, selected, notesOf, between }: Props = $props()

  const app = useApp()
  let text = $state('')

  const search = latest(() => {
    const asked = text.trim()
    return asked === '' ? undefined : () => app.ask({ type: 'searchMemory', text: asked })
  }, PAUSE_MS)

  const proposed = $derived(new Set(memory.proposals.map((one) => one.pageId)))
  /** On a phone, one list; with room, the folders, the root first as the server orders them. */
  const folders = $derived(narrow.current ? [['', memory.pages] as const] : [...byFolder(memory.pages)])

  function byFolder(pages: Memory['pages']): Map<string, Memory['pages']> {
    const folders = new Map<string, Memory['pages']>()
    for (const page of pages) {
      const known = folders.get(page.folder)
      if (known) known.push(page)
      else folders.set(page.folder, [page])
    }
    return folders
  }
</script>

<span class="relative flex flex-none items-center">
  <Icon name="search" class="pointer-events-none absolute left-4 text-muted" />
  <input
    type="search"
    class="control h-11 rounded-2xl! pl-11 max-mid:h-12 max-mid:text-16"
    aria-label={t.memoryPage.search}
    placeholder={t.memoryPage.search}
    autocomplete="off"
    bind:value={text}
  />
</span>

{@render between?.()}

{#if text.trim() !== ''}
  {#if search.failure}<Alert>{search.failure}</Alert>{/if}
  <p class="sr-only" role="status">{search.value ? t.search.results(search.value.length) : ''}</p>
  <ul class="flex flex-col gap-0.5">
    {#each search.value ?? [] as found (found.id)}
      <li>
        <a class="flex flex-col rounded-2xl px-3 py-2 hover:bg-field/60" href={pageHref(found.id)} onclick={() => (text = '')}>
          <span class="font-semibold">{found.title}</span>
          <span class="line-clamp-2 text-13 text-muted [overflow-wrap:anywhere]">
            {found.before}<strong class="font-semibold text-ink">{found.match}</strong>{found.after}
          </span>
        </a>
      </li>
    {/each}
  </ul>
  {#if search.value?.length === 0}<p class="px-3 text-muted">{t.memoryPage.nothingFound}</p>{/if}
{:else if memory.pages.length === 0}
  <p class="px-3 text-muted">{t.memoryPage.empty}</p>
{:else}
  <nav class="flex flex-col gap-1 max-mid:rounded-3xl max-mid:surface max-mid:py-2" aria-label={t.memoryPage.pages}>
    {#each folders as [folder, pages] (folder)}
      {#if !narrow.current}
        <h2 class="flex h-10 items-center gap-2.5 px-3 font-medium">
          <Icon name="folder" size={16} class="text-muted" />{folder || t.memoryPage.rootFolder}
        </h2>
      {/if}
      <ul class="flex flex-col gap-0.5">
        {#each pages as page (page.id)}
          <li>
            <a
              class={[
                'flex h-10 items-center gap-2.5 rounded-2xl px-3 mid:pl-8 max-mid:h-12 max-mid:px-4',
                page.id === selected ? 'bg-field font-semibold' : 'mid:text-muted hover:bg-field/60',
              ]}
              href={pageHref(page.id)}
              aria-current={page.id === selected ? 'page' : undefined}
            >
              <Icon name={more.fileText} size={16} class="text-muted" />
              <span class="min-w-0 flex-1 truncate">{page.title}</span>
              {#if proposed.has(page.id)}
                <span class="size-2 flex-none rounded-full bg-blue"><span class="sr-only">{t.memoryPage.proposed}</span></span>
              {/if}
              {#if narrow.current}<Icon name={more.chevronRight} size={16} class="text-muted" />{/if}
            </a>
          </li>
        {/each}
      </ul>
    {/each}
  </nav>
{/if}

{#if text.trim() === '' && memory.notes.length > 0}
  <section class="flex flex-col gap-1">
    <h2 class="px-3 pt-2 text-13 text-muted">{t.memoryPage.notesOf}</h2>
    <ul class="flex flex-col gap-0.5">
      {#each memory.notes as { agentId, count } (agentId)}
        {const agent = $derived(app.agent(agentId))}
        <li>
          <a
            class={['flex h-11 items-center gap-3 rounded-2xl px-2.5', agentId === notesOf ? 'bg-field' : 'hover:bg-field/60']}
            href={notesHref(agentId)}
            aria-current={agentId === notesOf ? 'page' : undefined}
          >
            <AgentBadge {agent} size={28} />
            <span class="min-w-0 flex-1 truncate font-medium">{agent.name}</span>
            <span class="text-13 text-muted">{t.memoryPage.notes(count)}</span>
          </a>
        </li>
      {/each}
    </ul>
  </section>
{/if}
