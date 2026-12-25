<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import type { Block, Question, Workspace } from '../lib/protocol'
  import { PAGES } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Confirm from '../ui/Confirm.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'
  import RowMenu from '../ui/RowMenu.svelte'
  import Act from './Act.svelte'
  import Blocks from './Blocks.svelte'
  import ChangeHere from './ChangeHere.svelte'
  import Share from './Share.svelte'
  import { changedWhen } from './values'

  type Props = {
    id: string
    workspace: Workspace
    /** Where the way back leads, on a screen that has one. */
    back?: string
  }
  let { id, workspace, back }: Props = $props()

  const app = useApp()
  const doing = new Asking()

  const asked = latest(() => {
    void workspace.pagesRev
    return () => app.ask({ type: 'livePage', id })
  })
  const page = $derived(asked.value)
  const mine = $derived(page?.mine === true && app.participates)
  const agent = $derived(page && app.agent(page.agentId))
  const buttons = $derived(page?.blocks.flatMap(({ body }) => (body.kind === 'button' ? [body] : [])) ?? [])

  let changing = $state.raw<Block>()
  let acting = $state.raw<(typeof buttons)[number]>()
  let sharing = $state(false)
  let removing = $state(false)

  const tell = (question: Question) => void doing.inTurn(question, () => app.ask(question))

  function remove() {
    removing = false
    tell({ type: 'removePage', id })
    location.hash = PAGES
  }

  const items = $derived([
    ...(mine && page && page.version > 1 ? [{ name: t.livePages.before, icon: more.history, chosen: () => tell({ type: 'restorePage', id }) }] : []),
    { name: t.livePages.pdf, icon: more.download, chosen: () => window.print() },
    ...(mine && page
      ? [
          { name: page.everybody ? t.livePages.onlyMe : t.livePages.everybody, icon: more.eye, chosen: () => tell({ type: 'sharePage', id, everybody: !page.everybody }) },
          { name: t.livePages.remove, icon: 'trash' as const, danger: true, chosen: () => (removing = true) },
        ]
      : []),
  ])
</script>

<header class="flex flex-none flex-wrap items-center gap-2 px-7 pt-5.5 pb-4 max-mid:px-4 max-mid:pt-3">
  {#if back}<IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} href={back} />{/if}
  <div class="min-w-0 flex-1 max-mid:basis-60">
    <h1 class="text-28 font-semibold break-words max-mid:text-22">{page?.title ?? ''}</h1>
    {#if page && agent}
      <p class="flex items-center gap-2 text-muted">
        <Bot {agent} size={22} state="resting" still />
        {t.livePages.keeps(agent.name, changedWhen(page.changedAt, roughNow()))}
      </p>
    {/if}
  </div>
  {#if page}
    <div class="actions flex flex-wrap items-center gap-2">
      {#if app.participates}
        {#each buttons as button (button.label)}
          <Button class="flex h-11 items-center gap-2 px-4 max-mid:px-3" onclick={() => (acting = button)}><Icon name={more.refresh} size={16} />{button.label}</Button>
        {/each}
      {/if}
      {#if mine}
        <Button class="flex h-11 items-center gap-2 px-4 max-mid:px-3" onclick={() => (sharing = true)}><Icon name={more.link} size={16} />{t.livePages.share}</Button>
      {/if}
      <span class="flex rounded-full border border-line"><RowMenu label={t.livePages.more} size={42} {items} /></span>
    </div>
  {/if}
</header>

<div class="content flex min-h-0 flex-1 flex-col gap-3.5 overflow-y-auto px-7 pb-6 max-mid:px-4" aria-live="polite">
  {#if asked.failure ?? doing.failure}<Alert>{asked.failure ?? doing.failure}</Alert>{/if}
  {#if page}
    <Blocks
      blocks={page.blocks}
      {page}
      onchange={mine ? (block) => (changing = block) : undefined}
      ontick={mine ? (block, item, done) => tell({ type: 'tickPage', id, block: block.id, item, done }) : undefined}
    />
  {/if}
</div>

{#if page && changing}
  <ChangeHere {page} block={changing} onclose={() => (changing = undefined)} />
{/if}
{#if page && acting}
  <Act {page} button={acting} onclose={() => (acting = undefined)} />
{/if}
{#if page && sharing}
  <Share {page} onclose={() => (sharing = false)} />
{/if}
{#if page && removing}
  <Confirm icon="trash" title={t.livePages.removeTitle} text={t.livePages.removeText(page.title)} confirmLabel={t.livePages.remove} onconfirm={remove} oncancel={() => (removing = false)} />
{/if}

<style>
  /* On paper there is the page alone, in the light colours, and all of it. */
  @media print {
    :global(:root) {
      color-scheme: light !important;
    }

    :global(:has(.printed)) {
      height: auto !important;
      overflow: visible !important;
    }

    :global(:has(.printed) > :not(:has(.printed), .printed)) {
      display: none !important;
    }

    .content {
      overflow: visible;
    }

    .actions {
      display: none;
    }
  }
</style>
