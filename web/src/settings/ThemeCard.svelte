<script lang="ts">
  import { chooseTheme, readTheme, watchLook } from '../lib/preferences'
  import { t } from '../lib/page-texts'
  import Segmented from '../ui/Segmented.svelte'
  import SettingRow from './SettingRow.svelte'

  let theme = $state(readTheme())
  // A bot may change it too.
  $effect(() => watchLook((look) => (theme = look.theme)))
</script>

<SettingRow name="tema" title={t.settingsPage.groups.tema} note={t.settingsPage.themeNote}>
  {#snippet end()}
    <Segmented
      label={t.settingsPage.groups.tema}
      options={(['light', 'dark', 'system'] as const).map((value) => ({ value, label: t.themes[value] }))}
      bind:value={() => theme, chooseTheme}
    />
  {/snippet}
</SettingRow>
