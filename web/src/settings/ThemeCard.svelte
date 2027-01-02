<script lang="ts">
  import { narrow } from '../lib/app.svelte'
  import { chooseTheme, readTheme, watchLook } from '../lib/preferences'
  import { t } from '../lib/page-texts'
  import Segmented from '../ui/Segmented.svelte'
  import SettingRow from './SettingRow.svelte'

  let theme = $state(readTheme())
  // A bot may change it too.
  $effect(() => watchLook((look) => (theme = look.theme)))
</script>

{#snippet choices()}
  <Segmented
    label={t.settingsPage.groups.tema}
    fill={narrow.current}
    options={(['light', 'dark', 'system'] as const).map((value) => ({ value, label: t.themes[value] }))}
    bind:value={() => theme, chooseTheme}
  />
{/snippet}

<!-- On a phone the three choices take a line of their own, as drawn. -->
<SettingRow name="tema" title={t.settingsPage.groups.tema} note={narrow.current ? undefined : t.settingsPage.themeNote}>
  {#snippet end()}
    {#if !narrow.current}{@render choices()}{/if}
  {/snippet}
  {#if narrow.current}{@render choices()}{/if}
</SettingRow>
