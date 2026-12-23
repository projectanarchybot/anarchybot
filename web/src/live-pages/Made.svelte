<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import { latest } from '../lib/latest.svelte'
  import { dayOf } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { Made } from '../lib/protocol'
  import { AGENTS, CHATS, conversationHref, livePageHref } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import type { IconSource } from '../ui/icons'
  import { more } from '../ui/moreIcons'
  import Segmented from '../ui/Segmented.svelte'
  import MadeTabs from './MadeTabs.svelte'
  import { colourOf, drawingOf } from './values'

  type Props = { agentId: string }
  let { agentId }: Props = $props()

  const app = useApp()
  const agent = $derived(app.agent(agentId))
  const COLOURS = { text: 'yellow', photo: 'green' } as const
  const asked = latest(() => {
    void app.workspace?.pagesRev
    return () => app.ask({ type: 'madeBy', agentId })
  })

  let kind = $state<'all' | Made['kind']>('all')
  const pinned = $derived(new Set(app.order.made))
  const list = $derived(
    (asked.value ?? [])
      .filter((one) => kind === 'all' || one.kind === kind)
      .toSorted((a, b) => Number(pinned.has(b.id)) - Number(pinned.has(a.id))),
  )

  const hrefOf = (one: Made) => (one.kind === 'page' ? livePageHref(one.id) : conversationHref(one.conversationId!))
  const iconOf = (one: Made): IconSource => (one.kind === 'page' ? drawingOf(one.icon) : one.kind === 'photo' ? 'image' : more.fileText)
</script>

<!-- What one bot already made, the pinned ones first. -->
<main class="flex h-full min-w-0 flex-1 flex-col mid:overflow-hidden mid:rounded-[24px] mid:surface">
  <header class="flex flex-none items-center gap-2.5 max-mid:px-3 max-mid:py-2 mid:h-19 mid:px-6">
    <IconButton icon={more.arrowLeft} label={t.back} size={44} iconSize={20} href={app.advanced ? AGENTS : CHATS} />
    <h1 class="min-w-0 flex-1 truncate text-18 font-semibold">{agent.name}</h1>
  </header>
  <MadeTabs {agentId} shown="made" />
  <div class="flex min-h-0 flex-1 flex-col items-center gap-3 overflow-y-auto px-8 pb-7 max-mid:px-4">
    <Segmented
      label={t.livePages.made.label}
      options={(['all', 'page', 'text', 'photo'] as const).map((value) => ({ value, label: t.livePages.made[value] }))}
      bind:value={kind}
    />
    {#if asked.failure}<Alert>{asked.failure}</Alert>{/if}
    {#if asked.value && list.length === 0}<p class="text-muted" role="status">{t.livePages.nothingMade}</p>{/if}
    <ul class="flex w-full max-w-140 flex-col gap-2">
      {#each list as one (one.id)}
        {const kept = $derived(pinned.has(one.id))}
        <li class="flex min-h-16 items-center gap-3 rounded-[18px] bg-field pr-2 pl-3">
          <a class="flex min-w-0 flex-1 items-center gap-3 py-2" href={hrefOf(one)}>
            <Icon name={iconOf(one)} color={one.kind === 'page' ? colourOf(one.icon) : COLOURS[one.kind]} size={36} />
            <span class="flex min-w-0 flex-1 flex-col">
              <span class="truncate font-semibold">{one.title}</span>
              <span class="truncate text-13 text-muted">{t.livePages.kinds[one.kind]}, {dayOf(one.at, roughNow())}</span>
            </span>
          </a>
          {#if app.participates}
            <IconButton
              icon={more.pin}
              label={kept ? t.livePages.unpin(one.title) : t.livePages.pin(one.title)}
              look={kept ? 'marked' : 'muted'}
              size={44}
              pressed={kept}
              onclick={() => void app.arrange('made', one.id, { pinned: !kept })}
            />
          {/if}
        </li>
      {/each}
    </ul>
  </div>
</main>
