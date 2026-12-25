<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import Chooser from '../scene/Chooser.svelte'
  import { known } from '../scene/choice.svelte'
  import Button from '../ui/Button.svelte'
  import SettingsCard from './SettingsCard.svelte'

  const app = useApp()
  const kept = $derived(known(app.background))
  let choosing = $state(false)
</script>

<SettingsCard group="fundo">
  {#snippet action()}
    <Button onclick={() => (choosing = true)} aria-label={t.background.changeNamed}>{t.background.change}</Button>
  {/snippet}
  <p class="text-muted">
    {kept.plain ? t.background.none : `${kept.daily ? t.background.daily : t.background.scenes[kept.scene]} · ${t.background.ways[kept.way]}`}
  </p>
</SettingsCard>

{#if choosing}<Chooser onclose={() => (choosing = false)} />{/if}
