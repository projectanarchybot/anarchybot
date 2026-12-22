<script lang="ts">
  import { chooseLanguage, type Language } from '../lib/preferences'
  import { t } from '../lib/page-texts'
  import { languageNames } from '../lib/texts'
  import Select from '../ui/Select.svelte'
  import SettingsCard from './SettingsCard.svelte'

  const current: Language = t.language.startsWith('pt') ? 'pt' : 'en'
</script>

<SettingsCard group="idioma">
  <Select aria-label={t.settingsPage.groups.idioma} value={current} onchoose={(chosen) => chooseLanguage(chosen as Language)}>
    {#each Object.entries(languageNames) as [value, name] (value)}
      <option {value}>{name}</option>
    {/each}
  </Select>
</SettingsCard>
