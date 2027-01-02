<script lang="ts">
  import { chooseLanguage, type Language } from '../lib/preferences'
  import { t } from '../lib/page-texts'
  import { tongueOf } from '../lib/tongue'
  import { languageNames } from '../lib/texts'
  import Select from '../ui/Select.svelte'
  import SettingRow from './SettingRow.svelte'

  const current = tongueOf(t.language)
</script>

<SettingRow name="idioma" title={t.settingsPage.groups.idioma} note={t.settingsPage.languageNote}>
  {#snippet end()}
    <Select look="outline" aria-label={t.settingsPage.groups.idioma} value={current} onchoose={(chosen) => chooseLanguage(chosen as Language)}>
      {#each Object.entries(languageNames) as [value, name] (value)}
        <option {value}>{name}</option>
      {/each}
    </Select>
  {/snippet}
</SettingRow>
