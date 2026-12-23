<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { usd } from '../lib/format'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import SettingsCard from './SettingsCard.svelte'

  type Props = { limit: number | undefined; dayLimit: number | undefined; used: number; estimated: boolean | undefined; wanted: boolean }
  let { limit, dayLimit, used, estimated, wanted }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const share = $derived(limit ? Math.min(1, used / limit) : 0)

  let changing = $state(false)
  /** An empty field means no limit, which the browser gives as null. */
  let typed = $state<number | null>(null)
  let typedForDay = $state<number | null>(null)

  const amount = (value: number | null) => (value === null || value < 0 ? undefined : value)

  async function save() {
    const saved = await asking.run(async () => {
      await app.change({ type: 'setLimit', limitUsd: amount(typed) })
      await app.change({ type: 'setDayLimit', limitUsd: amount(typedForDay) })
    })
    if (saved) changing = false
  }
</script>

{#snippet dollars(label: string, read: () => number | null, write: (value: number | null) => void, first = false)}
  <Field {label}>
    {#snippet children(field)}
      <input class="control h-12 max-mid:text-16" type="number" min="0" step="any" inputmode="decimal" data-autofocus={first || undefined} {...field} bind:value={read, write} />
    {/snippet}
  </Field>
{/snippet}

<SettingsCard group="limite" {wanted}>
  <div class="relative mx-auto w-55">
    <svg viewBox="0 0 220 116" fill="none" stroke-width="22" aria-hidden="true">
      <path d="M11 110a99 99 0 0 1 198 0" stroke="var(--field)" />
      <path d="M11 110a99 99 0 0 1 198 0" stroke="var(--blue)" pathLength="100" stroke-dasharray="{share * 100} 100" />
    </svg>
    <p class="absolute inset-x-0 bottom-0 flex flex-col items-center">
      <span class="text-28 font-semibold tabular-nums">{usd(used, estimated)}</span>
      <span class="text-13 text-muted">{limit === undefined ? t.form.noLimit : t.outOf(usd(limit))}</span>
    </p>
  </div>
  <p class="text-center text-13 text-muted">{t.settingsPage.atLimit}</p>
  <Button
    class="h-10 w-full px-4.5 max-mid:h-11"
    onclick={() => {
      typed = limit ?? null
      typedForDay = dayLimit ?? null
      changing = true
    }}
  >
    {t.settingsPage.changeLimit}
  </Button>
</SettingsCard>

{#if changing}
  <Dialog
    title={t.settingsPage.groups.limite}
    submitLabel={t.form.save}
    busy={asking.busy}
    onclose={() => (changing = false)}
    onsubmit={save}
  >
    <div class="flex flex-col gap-4">
      {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
      {@render dollars(t.settingsPage.limitInDollars, () => typed, (value) => (typed = value), true)}
      {@render dollars(t.settingsPage.dayLimitInDollars, () => typedForDay, (value) => (typedForDay = value))}
      <p class="text-13 text-muted">{t.settingsPage.emptyIsNoLimit}</p>
    </div>
  </Dialog>
{/if}
