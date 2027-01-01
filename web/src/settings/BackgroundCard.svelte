<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import Chooser from '../scene/Chooser.svelte'
  import { known } from '../scene/choice.svelte'
  import Button from '../ui/Button.svelte'
  import SettingRow from './SettingRow.svelte'

  const app = useApp()
  const kept = $derived(known(app.background))
  let choosing = $state(false)
</script>

<SettingRow name="fundo" title={t.settingsPage.groups.fundo} note={kept.plain ? t.background.none : `${kept.daily ? t.background.daily : t.background.scenes[kept.scene]} · ${t.background.ways[kept.way]}`}>
  {#snippet end()}
    <Button onclick={() => (choosing = true)} aria-label={t.background.changeNamed}>{t.background.change}</Button>
  {/snippet}
</SettingRow>

{#if choosing}<Chooser onclose={() => (choosing = false)} />{/if}
