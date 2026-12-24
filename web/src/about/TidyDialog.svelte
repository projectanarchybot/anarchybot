<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { TidyEvery } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import TitledModal from '../ui/TitledModal.svelte'

  let { onclose }: { onclose: () => void } = $props()

  const app = useApp()
  const asking = new Asking()
  /** Absent until what was chosen arrives, so that nothing else is saved over it. */
  let every = $state<TidyEvery>()
  void asking.run(async () => {
    every = (await app.ask({ type: 'memoryFindings' })).every
  })

  const save = () =>
    void asking.run(async () => {
      await app.ask({ type: 'setTidying', every: every! })
      onclose()
    })

  const options = (['never', 'week', 'month'] as const).map((value) => ({ value, label: t.about.tidyEvery[value] }))
</script>

<TitledModal title={t.about.tidy} {onclose}>
  <p class="text-15 leading-5.5 text-muted">{t.about.tidyHelp}</p>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  <Segmented label={t.about.tidy} fill {options} bind:value={() => every ?? 'week', (chosen) => (every = chosen)} />
  <div class="flex justify-end gap-2 pt-2">
    <Button look="quiet" onclick={onclose}>{t.cancel}</Button>
    <Button look="strong" disabled={every === undefined || asking.busy} onclick={save}>{t.form.save}</Button>
  </div>
</TitledModal>
