<script lang="ts">
  import { usd } from '../lib/format'
  import { t } from '../lib/page-texts'
  import IconButton from '../ui/IconButton.svelte'
  import Meter from '../ui/Meter.svelte'
  import { more } from '../ui/moreIcons'

  /** `unpriced`: what the model costs is not known. */
  type Props = { limit: number | undefined; spent: number; estimated: boolean | undefined; unpriced: boolean }
  let { limit = $bindable(), spent, estimated, unpriced }: Props = $props()

  const STEP_USD = 5

  /** An empty field means no limit. */
  function type(value: number) {
    limit = value >= 0 ? value : undefined
  }

  /** Stepping down past the last step takes the limit away. */
  function step(by: number) {
    const next = (limit ?? 0) + by
    limit = next > 0 ? next : undefined
  }
</script>

<section class="card">
  <div class="flex items-center justify-between">
    <h3 class="text-15 font-semibold" id="month-limit">{t.form.limit}</h3>
    <span class="text-13 text-muted tabular-nums">{t.form.used(usd(spent, estimated))}</span>
  </div>
  <div class="flex items-center gap-2">
    <span class="text-28 font-semibold" aria-hidden="true">{limit === undefined ? '' : 'US$'}</span>
    <input
      class="min-w-0 flex-1 rounded-lg bg-transparent text-28 font-semibold tabular-nums placeholder:text-muted"
      type="number"
      min="0"
      step="any"
      inputmode="decimal"
      aria-labelledby="month-limit"
      placeholder={t.form.noLimit}
      value={limit ?? ''}
      oninput={(event) => type(event.currentTarget.valueAsNumber)}
    />
    <IconButton icon={more.minus} label={t.form.lessLimit} look="field" disabled={limit === undefined} onclick={() => step(-STEP_USD)} />
    <IconButton icon="plus" label={t.form.moreLimit} look="field" onclick={() => step(STEP_USD)} />
  </div>
  {#if limit !== undefined}<Meter value={spent / limit} bars={40} />{/if}
  {#if unpriced}<p class="text-13 text-muted">{t.form.serviceCost}</p>{/if}
</section>
