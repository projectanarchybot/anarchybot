<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { lazy } from '../lib/lazy'
  import { t } from '../lib/page-texts'
  import type { Adjustment } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import { endedAt, labelOf, lookOf, placeOf, valueOf } from './adjusted'

  type Props = { conversation: ConversationView; adjustments: Adjustment[] }
  let { conversation, adjustments }: Props = $props()

  // Only under an answer that shows blocks of a page.
  const shownBlocks = lazy(() => import('../live-pages/Shown.svelte'))
  // Only under an answer that says why something was done.
  const whyRow = lazy(() => import('../care/WhyRow.svelte'))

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
  {const look = $derived(lookOf(setting, name))}
  <!-- What was pinned or moved is shown by its face, when it is a bot. -->
  {const moved = $derived(setting === 'pin' || setting === 'place' ? app.workspace?.agents.find((one) => !one.removed && one.name === name) : undefined)}
  <div class="flex min-h-16 items-center gap-3 rounded-[18px] bg-field px-3">
    {#if moved}<Bot agent={moved} size={36} state="resting" />{:else}<Icon name={look.icon} color={look.color} size={32} />{/if}
    <div class="min-w-0 flex-1">
      <p class="truncate text-14 leading-5 font-semibold">{title}</p>
      <p class="truncate text-13 leading-[18px] text-muted" role="status">{detail}</p>
    </div>
    {#if end}
      <Button look={end.strong ? 'strong' : 'quiet'} class={['h-11', end.strong ? 'px-4' : 'px-2']} aria-label="{end.label}: {title}" onclick={end.press}>{end.label}</Button>
    {/if}
  </div>
{/snippet}

{#each adjustments as one (one.id)}
  {const { setting, name, before, after } = $derived(one)}
  {#if setting.startsWith('why:')}
    {#await whyRow() then { default: WhyRow }}<WhyRow shown={one} />{/await}
  {:else if before !== undefined && after !== undefined}
    {const now = $derived(since[one.id])}
    {@render row(
      setting,
      `${labelOf(setting, name)}: ${valueOf(setting, endedAt(setting, after))}`,
      one.undone ? t.adjust.undone : now !== undefined ? t.adjust.changedSince(valueOf(setting, now)) : t.adjust.was(valueOf(setting, before)),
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
