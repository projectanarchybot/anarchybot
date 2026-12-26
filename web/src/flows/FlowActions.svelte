<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import Confirm from '../ui/Confirm.svelte'
  import type { FlowDraft } from './draft.svelte'

  type Props = {
    draft: FlowDraft
    /** The panel of a step has a save of its own. */
    saves: boolean
    onsave: () => void
    onrun: () => void
    onremove: () => void
    onaccept: () => void
    onpause: (paused: boolean) => void
  }
  let { draft, saves, onsave, onrun, onremove, onaccept, onpause }: Props = $props()

  const app = useApp()
  let removing = $state(false)
</script>

<!-- What is done with the whole flow. -->
{#if app.participates}
  {#if draft.proposed}
    <p class="min-w-0 flex-1 text-13 text-muted" role="status">{t.flows.proposedNote}</p>
    <Button class="h-11 px-4.5" onclick={onremove}>{t.flows.refuse}</Button>
    <Button look="strong" class="h-11 px-4.5" aria-busy={draft.saving.busy} onclick={onaccept}>{t.flows.accept}</Button>
  {:else}
    {#if !draft.fresh}<Button look="quiet" class="h-11 px-3" onclick={() => (removing = true)}>{t.remove}</Button>{/if}
    {#if !draft.fresh}
      <!-- On a phone it has a line of its own, and what was there before stays in one. -->
      <span class="max-mid:order-first max-mid:flex max-mid:w-full max-mid:flex-row-reverse max-mid:items-center max-mid:gap-2 mid:contents">
        <Button look="quiet" class="h-11 px-3" title={t.flows.pausedNote} onclick={() => onpause(!draft.paused)}>{draft.paused ? t.flows.resume : t.flows.pause}</Button>
        <span class="flex-1 text-13 text-muted" role="status">{draft.paused ? t.flows.pausedNote : ''}</span>
      </span>
    {/if}
    <span class={['flex-1', !draft.fresh && 'mid:hidden']}></span>
    {#if saves}<Button class="h-11 px-4.5" aria-busy={draft.saving.busy} disabled={draft.unchosen} onclick={onsave}>{t.form.save}</Button>{/if}
    <Button look="strong" class="h-11 px-4.5" disabled={draft.unchosen} onclick={onrun}>{t.flows.runNow}</Button>
  {/if}
{/if}

{#if removing}
  <Confirm
    icon="trash"
    title={t.form.removeTitle(draft.name)}
    text={t.flows.removeText}
    confirmLabel={t.form.removeConfirm(draft.name)}
    onconfirm={() => {
      removing = false
      onremove()
    }}
    oncancel={() => (removing = false)}
  />
{/if}
