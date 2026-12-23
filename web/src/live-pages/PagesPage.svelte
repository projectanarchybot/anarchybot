<script lang="ts">
  import { choosable } from '../lib/agents'
  import { narrow, useApp } from '../lib/app.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import { daysBetween, timeOfDay } from '../lib/format'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import type { LivePageLine, Workspace } from '../lib/protocol'
  import { APPS, livePageHref, newConversationHref, PAGES } from '../lib/route'
  import SectionPage from '../SectionPage.svelte'
  import Tabs from '../shell/Tabs.svelte'
  import Alert from '../ui/Alert.svelte'
  import Examples from '../ui/Examples.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import NoBot from '../ui/NoBot.svelte'
  import PageView from './PageView.svelte'
  import { changedWhen, colourOf, drawingOf } from './values'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const route = $derived(app.route.page === 'paginas' ? app.route : undefined)

  const asked = latest(() => {
    void workspace.pagesRev
    return () => app.ask({ type: 'livePages' })
  })
  const lines = $derived(asked.value)

  let query = $state('')
  const shown = $derived(lines?.filter((one) => one.title.toLocaleLowerCase(t.language).includes(query.trim().toLocaleLowerCase(t.language))) ?? [])
  /** With room beside the list, the latest page shows until another is chosen. */
  const id = $derived(route?.id ?? (narrow.current ? undefined : lines?.[0]?.id))

  /** Who is asked for a new one: who the person talks to first, or else the first there. */
  const helper = $derived(choosable(workspace.agents).find((one) => one.id === app.assistantId) ?? choosable(workspace.agents)[0])

  function askFor(said: string) {
    if (!helper) return
    app.newRequest = said
    location.hash = newConversationHref(helper.id)
  }

  const whenOf = ({ id: one, changedAt }: LivePageLine): string => {
    const now = roughNow()
    if (one !== id) return changedWhen(changedAt, now)
    // The one on screen says since when it is as it is.
    return t.livePages.updated(daysBetween(changedAt, now) === 0 ? timeOfDay(changedAt) : changedWhen(changedAt, now))
  }
</script>

{#snippet add()}
  {#if app.participates && helper}<IconButton icon="plus" label={t.livePages.ask} size={narrow.current ? 44 : 36} look={narrow.current ? 'outline' : 'bare'} onclick={() => askFor(t.livePages.askStart)} />{/if}
{/snippet}

{#snippet list()}
  <label class="flex h-11 flex-none items-center gap-2.5 rounded-full border border-line bg-panel px-4 text-muted">
    <Icon name="search" size={17} />
    <input class="min-w-0 flex-1 bg-transparent text-ink outline-none placeholder:text-muted max-mid:text-16" type="search" aria-label={t.livePages.search} placeholder={t.livePages.search} bind:value={query} />
  </label>
  {#if !narrow.current}
    <div class="flex items-center gap-2 px-1 pt-2">
      <h2 class="min-w-0 flex-1 text-13 font-medium text-muted">{t.livePages.yours}</h2>
      {@render add()}
    </div>
  {/if}
  {#if asked.failure}<Alert>{asked.failure}</Alert>{/if}
  {#if lines && lines.length > 0 && shown.length === 0}<p class="px-1 text-muted" role="status">{t.livePages.noMatch}</p>{/if}
  <ul class="flex flex-col gap-0.5">
    {#each shown as one (one.id)}
      {const agent = $derived(app.agent(one.agentId))}
      <li>
        <a
          class={['flex min-h-15.5 items-center gap-3 rounded-[20px] px-3', one.id === id && 'bg-card shadow-sm']}
          href={livePageHref(one.id)}
          aria-current={one.id === id ? 'page' : undefined}
        >
          <Icon name={drawingOf(one.icon)} color={colourOf(one.icon)} size={44} />
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="truncate text-15 font-semibold">{one.title}</span>
            <span class="truncate text-13 text-muted">{agent.name}, {whenOf(one)}</span>
          </span>
        </a>
      </li>
    {/each}
  </ul>
{/snippet}

{#snippet empty()}
  <div class="flex flex-col gap-4">
    <p class="max-w-130 text-muted">{t.livePages.none}</p>
    {#if !helper}
      <NoBot />
    {:else if app.participates}
      <Examples
        label={t.livePages.examples}
        examples={t.livePages.ready.map((one) => ({ ...one, agent: helper }))}
        onuse={(key) => askFor(t.livePages.ready.find((one) => one.key === key)!.said)}
      />
    {/if}
  </div>
{/snippet}

{#if narrow.current && id === undefined}
  <SectionPage app="paginas" back={APPS} aside={add}>
    <div class="flex flex-col gap-3">
      {#if lines?.length === 0}{@render empty()}{:else}{@render list()}{/if}
    </div>
  </SectionPage>
{:else if lines?.length === 0 && id === undefined}
  <SectionPage app="paginas">{@render empty()}</SectionPage>
{:else}
  {#if !narrow.current}
    <aside class="flex w-69 flex-none flex-col gap-2 overflow-y-auto" aria-label={t.livePages.yours}>{@render list()}</aside>
  {/if}
  <div class="flex min-h-0 min-w-0 flex-1 flex-col max-mid:h-full">
    <main class="printed flex min-h-0 flex-1 flex-col mid:overflow-hidden mid:rounded-[24px] mid:surface">
      {#if id !== undefined}
        {#key id}<PageView {id} {workspace} back={narrow.current ? PAGES : undefined} />{/key}
      {/if}
    </main>
    {#if narrow.current}<Tabs />{/if}
  </div>
{/if}
