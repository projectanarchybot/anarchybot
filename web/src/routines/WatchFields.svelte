<script lang="ts">
  import { t } from '../lib/page-texts'
  import type { RoutinePlan } from '../lib/protocol'
  import Segmented from '../ui/Segmented.svelte'

  type Props = { draft: RoutinePlan }
  let { draft = $bindable() }: Props = $props()

  /** The currency of who reads, for a limit that has none yet. */
  const CURRENCY = t.language.startsWith('pt') ? 'BRL' : 'USD'

  function limit(written: string) {
    const amount = Number(written)
    draft.watch!.below = written && amount > 0 ? { cents: Math.round(amount * 100), currency: draft.watch!.below?.currency ?? CURRENCY } : undefined
  }
</script>

<!-- What a watch looks at: its page and what matters there. News has no page: the task says what to look for. -->
{#if draft.watch && draft.check}
  <div class="flex flex-col gap-2">
    <span class="font-medium" aria-hidden="true">{t.watches.kind}</span>
    <Segmented
      label={t.watches.kind}
      options={[
        { value: 'price', label: t.watches.kinds.price },
        { value: 'page', label: t.watches.kinds.page },
      ]}
      fill
      bind:value={() => draft.watch!.kind, (kind) => (draft.watch = { ...draft.watch!, kind: kind as 'price' | 'page', below: undefined })}
    />
  </div>
  <label class="flex flex-col gap-2 font-medium">
    {t.watches.address}
    <input class="control h-12 font-normal max-mid:text-16" autocomplete="off" spellcheck="false" placeholder={t.routinesPage.pagePlaceholder} required bind:value={draft.check.of} />
  </label>
  <label class="flex flex-col gap-2 font-medium">
    {t.watches.lookFor}
    <input class="control h-12 font-normal max-mid:text-16" autocomplete="off" maxlength="120" bind:value={() => draft.watch!.lookFor ?? '', (words) => (draft.watch!.lookFor = words || undefined)} />
  </label>
  {#if draft.watch.kind === 'price'}
    <label class="flex flex-col gap-2 font-medium">
      {t.watches.limit}
      <input
        class="control h-12 font-normal tabular-nums max-mid:text-16"
        type="number"
        min="0.01"
        step="0.01"
        inputmode="decimal"
        value={draft.watch.below ? draft.watch.below.cents / 100 : ''}
        oninput={(event) => limit(event.currentTarget.value)}
      />
    </label>
  {/if}
{/if}
