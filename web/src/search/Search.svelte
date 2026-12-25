<script lang="ts">
  import { onDestroy } from 'svelte'
  import { narrow, useApp } from '../lib/app.svelte'
  import { now } from '../lib/clock.svelte'
  import { choosable } from '../lib/agents'
  import { writtenAt } from '../lib/page-format'
  import { latest } from '../lib/latest.svelte'
  import type { Found } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Bot from '../ui/Bot.svelte'
  import Alert from '../ui/Alert.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import Modal from '../ui/Modal.svelte'
  import NoBot from '../ui/NoBot.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import { more } from '../ui/moreIcons'
  import Filters from './Filters.svelte'
  import { keepFilters, narrows, readFilters, toSearch } from './filters'
  import { botLines, keptLines, type Line } from './lines'
  import Offers from './Offers.svelte'

  /** Long enough not to ask at every letter of a word being typed. */
  const PAUSE_MS = 80

  const app = useApp()
  const id = $props.id()
  const titleId = `${id}-title`
  const listId = `${id}-found`
  const optionId = (index: number) => `${id}-found-${index}`

  let text = $state('')
  let where = $state<'all' | 'project'>('all')
  let show = $state<'all' | 'unread' | 'pinned'>('all')
  let field = $state<HTMLInputElement>()
  let narrowing = $state.raw(readFilters(location.hash))

  // Kept in the address while the search is open.
  $effect(() => keepFilters(narrowing))
  onDestroy(() => keepFilters({}))

  const projectId = $derived(where === 'project' ? app.workspace?.project?.id : undefined)
  const search = latest(() => {
    const asked = text.trim()
    const within = projectId
    const filters = narrows(narrowing) ? toSearch(narrowing) : undefined
    if (calling || show !== 'all' || (asked === '' && !filters)) return undefined
    return () => app.ask({ type: 'search', text: asked, projectId: within, filters })
  }, PAUSE_MS)
  /** An @ calls a bot by name instead of looking for words. */
  const calling = $derived(text.startsWith('@'))
  const typed = $derived((calling ? text.slice(1) : text).trim())
  const found = $derived(search.value ?? [])
  const conversations = $derived(new Set(found.map((one) => one.conversationId)).size)

  const unreadCount = $derived(app.workspace ? keptLines(app.workspace, app.order, 'unread', '').length : 0)
  /** The bots called, then what the filter keeps. */
  const lines = $derived.by((): Line[] => {
    const workspace = app.workspace
    if (!workspace) return []
    const called = calling ? botLines(workspace, typed) : []
    return show === 'all' ? called : [...called, ...keptLines(workspace, app.order, show, typed)]
  })
  const count = $derived(lines.length + found.length)

  /** The result Enter goes to: the first, until the arrows move. */
  let at = $derived.by(() => {
    void found
    void lines
    return 0
  })

  /** What the list says when a filter or a call leaves it empty. */
  const nothing = $derived.by(() => {
    if (lines.length > 0) return undefined
    if (calling) return t.contacts.noBot
    return show === 'unread' ? t.contacts.noUnread : show === 'pinned' ? t.contacts.noPinned : undefined
  })

  function go(line: Line) {
    close()
    location.hash = line.href
  }

  const close = () => (app.searching = false)

  function choose() {
    const line = lines[at]
    const message = found[at - lines.length]
    if (line) go(line)
    else if (message) void app.goTo(message)
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.isComposing || count === 0) return
    if (event.key === 'ArrowDown') at = (at + 1) % count
    else if (event.key === 'ArrowUp') at = (at + count - 1) % count
    else if (event.key === 'Enter') choose()
    else return
    event.preventDefault()
  }

  function clearOrClose() {
    if (text === '') return close()
    text = ''
    field?.focus()
  }

  const author = (one: Found) => (one.agentId === undefined ? undefined : app.agent(one.agentId))
</script>

<Modal labelledby={titleId} placement="search" width={680} onclose={close}>
  <h2 class="sr-only" id={titleId}>{t.openSearch}</h2>
  <div class="flex min-h-0 grow flex-col gap-3 p-3 max-mid:px-4 max-mid:pt-2">
    <div class="flex flex-none items-center gap-2">
      {#if narrow.current}
        <IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} onclick={close} />
      {/if}
      <span class="relative flex min-w-0 flex-1 items-center">
        <Icon name="search" class="pointer-events-none absolute left-4 text-muted" />
        <input
          class="control h-14 rounded-2xl! pr-13 pl-11 text-16 max-mid:h-12 max-mid:pr-4"
          role="combobox"
          aria-label={t.search.field}
          aria-expanded={count > 0}
          aria-controls={listId}
          aria-activedescendant={count > 0 ? optionId(at) : undefined}
          aria-autocomplete="list"
          autocomplete="off"
          autocapitalize="off"
          spellcheck="false"
          enterkeyhint="search"
          placeholder={t.search.field}
          data-autofocus
          bind:this={field}
          bind:value={text}
          {onkeydown}
        />
        {#if !narrow.current}
          <span class="absolute right-2">
            <IconButton icon="x" label={text === '' ? t.close : t.search.clear} onclick={clearOrClose} />
          </span>
        {/if}
      </span>
    </div>

    <div class="flex flex-none">
      <Segmented
        label={t.contacts.show}
        fill
        options={[
          { value: 'all', label: t.contacts.all },
          { value: 'unread', label: t.contacts.unread(unreadCount) },
          { value: 'pinned', label: t.contacts.pinned },
        ]}
        bind:value={show}
      />
    </div>

    {#if show === 'all' && !calling}
      <div class="flex flex-none items-center justify-between gap-3 px-1.5 max-mid:px-0">
        <Segmented
          label={t.search.where}
          fill={narrow.current}
          options={[
            { value: 'all', label: t.search.everywhere },
            { value: 'project', label: t.search.here },
          ]}
          bind:value={where}
        />
        {#if !narrow.current && conversations > 0}
          <p class="text-13 text-muted">{t.search.conversations(conversations)}</p>
        {/if}
      </div>
      <Filters bind:narrowing />
    {/if}

    {#if search.failure}<Alert>{search.failure}</Alert>{/if}
    {#if show === 'all' && !calling}<Offers {typed} />{/if}
    {#if choosable(app.workspace?.agents ?? []).length === 0}<NoBot onfollow={close} />{/if}
    <p class={['text-muted', count > 0 ? 'sr-only' : 'px-3 pb-2']} role="status">
      {nothing ?? (lines.length > 0 ? t.contacts.found(count) : search.value ? t.search.results(found.length) : '')}
    </p>

    <!-- A list with nothing in it is not announced as one. -->
    <div
      class="flex max-h-[50dvh] min-h-0 flex-col gap-0.5 overflow-y-auto [scrollbar-width:thin] max-mid:max-h-none"
      id={listId}
      role={count > 0 ? 'listbox' : undefined}
      aria-label={count > 0 ? t.search.found : undefined}
    >
      {#each lines as line, index (line.key)}
        <button
          type="button"
          role="option"
          id={optionId(index)}
          tabindex="-1"
          aria-selected={index === at}
          class={['flex h-15 flex-none items-center gap-3 rounded-[18px] bg-field px-3.5 text-left', index > 0 && 'mt-3']}
          onclick={() => go(line)}
        >
          {#if line.agent}<Bot agent={line.agent} size={36} state={app.stateOf(line.agent.id)} />{:else}<IconTile icon={more.user} tone="field" />{/if}
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="truncate leading-5 font-semibold">{line.title}</span>
            <span class="truncate text-13 leading-[18px] text-muted">{line.note}</span>
          </span>
          {#if line.unread}<span class="size-2.5 flex-none rounded-full bg-orange"><span class="sr-only">{t.unread}</span></span>{/if}
          {#if !narrow.current}<Icon name="cornerDownLeft" size={16} class={index === at ? 'text-muted' : 'invisible'} />{/if}
        </button>
      {/each}
      {#each found as one, position (one.messageId)}
        {const index = $derived(lines.length + position)}
        {const agent = $derived(author(one))}
        <button
          type="button"
          role="option"
          id={optionId(index)}
          tabindex="-1"
          aria-selected={index === at}
          class={['flex flex-none items-start gap-3.5 rounded-[18px] px-3 py-3 text-left max-mid:px-0', index === at ? 'mid:bg-field' : 'hover:bg-field/60']}
          onclick={() => void app.goTo(one)}
          {@attach (option) => {
            if (index === at) option.scrollIntoView({ block: 'nearest' })
          }}
        >
          {#if agent}
            <Bot {agent} />
          {:else}
            <IconTile icon={more.user} tone="field" />
          {/if}
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="flex items-baseline gap-3">
              <span class="min-w-0 flex-1 truncate font-semibold">{one.title}</span>
              <span class="sr-only">{agent?.name ?? t.you}</span>
              <span class="flex-none text-13 text-muted tabular-nums">{writtenAt(one.at, now(), narrow.current)}</span>
            </span>
            <span class="line-clamp-2 text-muted [overflow-wrap:anywhere]">
              {one.before}<strong class="font-semibold text-ink">{one.match}</strong>{one.after}
            </span>
          </span>
          {#if !narrow.current}
            <Icon name="cornerDownLeft" size={16} class={index === at ? '' : 'invisible'} />
          {/if}
        </button>
      {/each}
    </div>
  </div>
</Modal>
