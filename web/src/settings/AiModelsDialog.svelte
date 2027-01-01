<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { price } from '../lib/format'
  import { t } from '../lib/page-texts'
  import type { AiModel, AiReport, ProviderInfo } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import SearchField from '../ui/SearchField.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import Switch from '../ui/Switch.svelte'
  import Tag from '../ui/Tag.svelte'
  import WindowedList from '../ui/WindowedList.svelte'
  import type { Ai } from './ais'

  /** Every model of a linked service, with its price, and which of them stand among those of a bot. */
  type Props = { ai: Ai; linked: ProviderInfo; onclose: () => void }
  let { ai, linked, onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  const words = $derived(t.ais)
  let report = $state.raw<AiReport>()
  let sought = $state('')

  /** The chosen first, as they were when the list arrived: a row never runs away from the finger. */
  let first = $state.raw(new Set<string>())

  const load = () =>
    void asking.run(async () => {
      first = new Set(linked.models)
      report = await app.ask({ type: 'aiModels', id: ai.id })
    })
  onMount(load)

  const chosen = $derived(new Set(linked.models))
  const ordered = $derived(report?.models?.toSorted((a, b) => Number(first.has(b.id)) - Number(first.has(a.id))) ?? [])
  const shown = $derived.by(() => {
    const typed = sought.trim().toLocaleLowerCase()
    return typed === '' ? ordered : ordered.filter((one) => `${one.name} ${one.id}`.toLocaleLowerCase().includes(typed))
  })

  function priced({ input, output, free }: AiModel): string {
    if (free) return words.free
    return input === undefined || output === undefined ? words.noPrice : words.price(price(input), price(output))
  }

  function use(id: string, on: boolean) {
    const models = on ? [...linked.models, id] : linked.models.filter((one) => one !== id)
    void asking.inTurn(id, async () => {
      await app.ask({ type: 'linkAi', id: ai.id, models })
      await app.change({ type: 'settings' })
    })
  }
</script>

<Dialog title={words.modelsTitle(ai.name)} submitLabel={t.close} {onclose} onsubmit={onclose}>
  <div class="flex h-[60dvh] flex-col gap-3">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    {#if report?.problem}<Alert>{t.services.problems[report.problem as 'key' | 'offline' | 'failing']}</Alert>{/if}
    {#if report?.models}
      <SearchField label={words.search} bind:value={sought} />
      {#if shown.length === 0}
        <p class="text-13 text-muted">{t.otherTools.noMatch}</p>
      {/if}
      <WindowedList items={shown} label={words.modelsTitle(ai.name)} gap={4}>
        {#snippet row(model)}
          <div class="flex min-h-12 items-center gap-3">
            <div class="min-w-0 flex-1">
              <span class="block leading-5 font-medium wrap-anywhere">{model.name}</span>
              <span class="block text-12 text-muted">{priced(model)}</span>
            </div>
            {#if model.free}<Tag tone="green">{words.free}</Tag>{/if}
            <Switch
              aria-label={words.use(model.name)}
              disabled={chosen.has(model.id) && chosen.size === 1}
              bind:checked={() => chosen.has(model.id), (on) => use(model.id, on)}
            />
          </div>
        {/snippet}
      </WindowedList>
    {:else if asking.failure || report?.problem}
      <Button class="h-11 w-full" onclick={load}>{t.otherTools.retry}</Button>
    {:else}
      <p class="flex items-center gap-2.5 text-13 text-muted" role="status"><Spinner size={16} />{words.loading}</p>
    {/if}
  </div>
</Dialog>
