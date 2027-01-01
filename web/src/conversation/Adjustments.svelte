<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { lazy } from '../lib/lazy'
  import { t } from '../lib/page-texts'
  import type { Adjustment } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import ChangeRow from './ChangeRow.svelte'
  import { labelOf, lookOf, placeOf, rowOf } from './adjusted'

  type Props = { conversation: ConversationView; adjustments: Adjustment[] }
  let { conversation, adjustments }: Props = $props()

  // Only under an answer that shows blocks of a page.
  const shownBlocks = lazy(() => import('../live-pages/Shown.svelte'))
  // Only under an answer that says why something was done.
  const whyRow = lazy(() => import('../care/WhyRow.svelte'))
  // Only under an answer that prepared something of the server.
  const serverDeed = lazy(() => import('./ServerDeed.svelte'))

  const FACED = ['pin', 'place', 'new_bot', 'bot_name', 'bot_model', 'bot_effort', 'bot_tools']

  const app = useApp()
  /** How each one that could not be undone is now. */
  const since = $state<Record<string, string>>({})
  let failure = $state<string | undefined>()

  function undo({ id }: Adjustment) {
    failure = undefined
    app.ask({ type: 'undoAdjustment', id }).then(
      (now) => now !== undefined && (since[id] = now),
      (error: unknown) => (failure = why(error)),
    )
  }
</script>

{#snippet row(setting: string, title: string, detail: string, end?: { label: string; strong?: boolean; press: () => void }, name?: string)}
  <!-- What is about one bot is shown by its face. -->
  {const bot = $derived(FACED.includes(setting) ? app.workspace?.agents.find((one) => !one.removed && one.name === name) : undefined)}
  <ChangeRow look={lookOf(setting, name)} {bot} {title} {detail} {end} />
{/snippet}

{#each adjustments as one (one.id)}
  {const { setting, name, before, after } = $derived(one)}
  {#if setting.startsWith('why:')}
    {#await whyRow() then { default: WhyRow }}<WhyRow shown={one} />{/await}
  {:else if setting.startsWith('server:')}
    {#await serverDeed() then { default: ServerDeed }}<ServerDeed card={one} />{/await}
  {:else if before !== undefined && after !== undefined}
    {const now = $derived(since[one.id])}
    {const said = $derived(rowOf(one))}
    {@render row(
      setting,
      said.title,
      one.undone ? t.adjust.undone : now !== undefined ? said.since(now) : said.detail,
      one.undone || now !== undefined || !app.participates ? undefined : { label: t.adjust.undo, press: () => undo(one) },
      name,
    )}
  {:else if setting === 'page'}
    {#await shownBlocks() then { default: Shown }}<Shown {conversation} id={one.id} />{/await}
  {:else if setting === 'examples'}
    <div class="flex flex-col gap-2" role="group" aria-label={t.adjust.examplesLabel}>
      {#each t.adjust.examples as example (example)}
        <Button class="min-h-11 px-4 py-2" onclick={() => app.send(conversation, example)} inert={!app.participates}>{example}</Button>
      {/each}
    </div>
  {:else}
    {const place = $derived(placeOf(setting))}
    {#if place}
      {@render row(setting, labelOf(setting), place.where, { label: t.adjust.open, strong: true, press: () => (location.hash = place.href) })}
    {/if}
  {/if}
{/each}
{#if failure}<Alert>{failure}</Alert>{/if}
