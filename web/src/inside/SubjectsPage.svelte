<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import { daysBetween, since } from '../lib/format'
  import { t } from '../lib/page-texts'
  import type { ConversationSummary } from '../lib/protocol'
  import { conversationHref, CHATS, newConversationHref } from '../lib/route'
  import Button from '../ui/Button.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import SearchField from '../ui/SearchField.svelte'
  import InsidePage from './InsidePage.svelte'
  import { subjectsOf } from './subjects'

  /** Every subject of one bot, with the main conversation first. */
  let { agentId }: { agentId: string } = $props()

  /** Shown at once; more come when asked for. */
  const PAGE = 50
  const weekday = new Intl.DateTimeFormat(t.language, { weekday: 'long' })

  const app = useApp()
  const agent = $derived(app.agent(agentId))
  const subjects = $derived(subjectsOf(app.workspace?.conversations ?? [], agentId))
  let words = $state('')
  let shown = $state(PAGE)
  const wanted = $derived(words.trim().toLocaleLowerCase(t.language))
  const found = (one: ConversationSummary) => `${one.title}\n${one.latest}`.toLocaleLowerCase(t.language).includes(wanted)
  const others = $derived(subjects.others.filter(found))
  const back = $derived(subjects.main ?? subjects.others[0])

  /** A time today, "yesterday", the day of the week within a week and then the date. */
  function when(at: number): string {
    const ago = daysBetween(at, roughNow())
    return ago > 1 && ago < 7 ? weekday.format(at).replace('-feira', '') : since(at, roughNow())
  }
</script>

{#snippet card(one: ConversationSummary, name: string)}
  <li>
    <a class="flex h-17 items-center gap-3 rounded-[20px] surface px-3" href={conversationHref(one.id)}>
      <IconTile icon="messageCircle" tone={agent.color} size={34} />
      <span class="flex min-w-0 flex-1 flex-col">
        <span class="truncate text-16 font-semibold">{name}</span>
        <span class="truncate text-13 text-muted">{one.latest}</span>
      </span>
      <span class="flex flex-none flex-col items-end gap-2">
        {#if one.updatedAt}<span class="text-12 text-muted tabular-nums">{when(one.updatedAt)}</span>{/if}
        {#if app.hasNews(one)}<span class="size-2.25 rounded-full bg-orange"><span class="sr-only">{t.inside.news}</span></span>{/if}
      </span>
    </a>
  </li>
{/snippet}

{#snippet start()}
  {#if app.participates}<IconButton icon="squarePen" label={t.newSubject} look="strong" size={44} href={newConversationHref(agentId)} />{/if}
{/snippet}

<InsidePage title={t.inside.subjects} sub={agent.name} back={back ? conversationHref(back.id) : CHATS} aside={start}>
  <SearchField label={t.inside.search} class="h-12 flex-none bg-panel" bind:value={words} />
  <ul class="flex flex-col gap-2">
    {#if subjects.main && found(subjects.main)}{@render card(subjects.main, t.inside.main)}{/if}
  </ul>
  {#if others.length > 0}
    <h2 class="px-2.5 pt-3 pb-1 text-13 font-medium text-muted">{t.inside.subjects}</h2>
    <ul class="flex flex-col gap-2">
      {#each others.slice(0, shown) as one (one.id)}
        {@render card(one, one.title)}
      {/each}
    </ul>
    {#if others.length > shown}<Button class="h-11 flex-none px-4.5" onclick={() => (shown += PAGE)}>{t.inside.more}</Button>{/if}
  {:else if wanted && !(subjects.main && found(subjects.main))}
    <p class="py-6 text-center text-muted">{t.inside.noneFound}</p>
  {/if}
</InsidePage>
