<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { Engine, Settings, Workspace } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import { engineName } from '../lib/texts'
  import ModelChoice from '../agents/ModelChoice.svelte'
  import { modelName } from '../lib/page-agents'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import ItemRow from './ItemRow.svelte'
  import SettingsCard from './SettingsCard.svelte'

  type Props = { settings: Settings; workspace: Workspace }
  let { settings, workspace }: Props = $props()

  /** The parts that can be kept, in percent. */
  const PARTS = [0, 10, 20, 30, 50]
  const options = PARTS.map((part) => ({ value: String(part), label: part === 0 ? t.tight.nothing : `${part}%` }))

  const app = useApp()
  const asking = new Asking()

  let changing = $state<'kept' | 'spare'>()
  let part = $state('0')
  let engine = $state<Engine>('codex')
  let model = $state('')
  let from = $state('0')

  /** The percent left from which the spare one comes in. */
  const FROM = [0, 5, 10, 20]
  const froms = FROM.map((left) => ({ value: String(left), label: left === 0 ? t.tight.atTheEnd : `${left}%` }))

  const kept = $derived(settings.keptPercent ?? 0)
  const spare = $derived(settings.spare)
  /** The model of a service is told by the name the person gave the service. */
  const spareName = $derived.by(() => {
    if (!spare) return undefined
    const [, id, own] = /^@([^:]+):(.+)$/.exec(spare.model) ?? []
    const service = settings.providers.find((one) => one.id === id)
    return service ? `${service.name}, ${own}` : [engineName(spare, workspace), modelName(spare.model, workspace)].filter(Boolean).join(', ')
  })

  const spareDetail = (name: string) => (settings.spareAt ? t.tight.answersFrom(name, settings.spareAt) : t.tight.answers(name))

  function keep() {
    part = String(kept)
    asking.failure = undefined
    changing = 'kept'
  }

  function choose() {
    engine = spare?.engine ?? 'codex'
    model = spare?.model ?? workspace.models.codex[0] ?? ''
    from = String(settings.spareAt ?? 0)
    asking.failure = undefined
    changing = 'spare'
  }

  async function save(change: Parameters<typeof app.change>[0]) {
    if (await asking.run(() => app.change(change))) changing = undefined
  }
</script>

{#snippet change(label: string, open: () => void)}
  <Button class="h-9 px-3.5 max-mid:h-11" aria-label={label} onclick={open}>{t.tight.change}</Button>
{/snippet}

<SettingsCard group="aperto">
  <ul class="flex flex-col gap-3">
    <ItemRow title={t.tight.keep} detail={kept ? t.tight.keeping(kept) : t.tight.keepingNothing} wrap>
      {#snippet end()}{@render change(t.tight.changeKept, keep)}{/snippet}
    </ItemRow>
    <li class="h-px bg-line" aria-hidden="true"></li>
    <ItemRow title={t.tight.spare} detail={spareName ? spareDetail(spareName) : t.tight.noSpareNow} wrap>
      {#snippet end()}{@render change(t.tight.changeSpare, choose)}{/snippet}
    </ItemRow>
  </ul>
  <p class="text-13 text-muted">{t.tight.waits}</p>
</SettingsCard>

{#snippet failure()}
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
{/snippet}

{#if changing === 'kept'}
  <Dialog
    title={t.tight.keep}
    submitLabel={t.form.save}
    busy={asking.busy}
    onclose={() => (changing = undefined)}
    onsubmit={() => void save({ type: 'setKeptPercent', percent: Number(part) })}
  >
    <div class="flex flex-col gap-4">
      {@render failure()}
      <p class="text-15 text-muted">{t.tight.keepAsk}</p>
      <Segmented label={t.tight.keep} fill {options} bind:value={part} />
    </div>
  </Dialog>
{:else if changing === 'spare'}
  <Dialog
    title={t.tight.spare}
    submitLabel={t.form.save}
    busy={asking.busy}
    onclose={() => (changing = undefined)}
    onsubmit={() => void save({ type: 'setSpare', spare: { engine, model }, at: Number(from) })}
  >
    {#snippet aside()}
      {#if spare}<Button look="quiet" class="h-10 px-2" onclick={() => void save({ type: 'setSpare' })}>{t.tight.without}</Button>{/if}
    {/snippet}
    <div class="flex flex-col gap-4">
      {@render failure()}
      <p class="text-15 text-muted">{t.tight.spareAsk}</p>
      <ModelChoice {workspace} bind:engine bind:model />
      <div class="flex flex-col gap-2">
        <p class="font-medium">{t.tight.from}</p>
        <Segmented label={t.tight.from} fill options={froms} bind:value={from} />
      </div>
    </div>
  </Dialog>
{/if}
