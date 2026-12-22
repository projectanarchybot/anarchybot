<script lang="ts">
  import { chooseTheme, readTheme } from '../lib/preferences'
  import { t } from '../lib/page-texts'
  import Segmented from '../ui/Segmented.svelte'
  import SettingsCard from './SettingsCard.svelte'

  let theme = $state(readTheme())
</script>

<SettingsCard group="tema">
  <Segmented
    label={t.settingsPage.groups.tema}
    fill
    options={(['light', 'dark', 'system'] as const).map((value) => ({ value, label: t.themes[value] }))}
    bind:value={
      () => theme,
      (chosen) => {
        theme = chosen
        chooseTheme(chosen)
      }
    }
  />
</SettingsCard>
