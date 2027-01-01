<script lang="ts">
  import { t } from '../lib/page-texts'
  import SettingsCard from './SettingsCard.svelte'

  /** `store` is the page of the extension in the store of Chrome. */
  let { store }: { store: string } = $props()
</script>

<SettingsCard group="extensao">
  <p class="text-13 text-muted">{t.extension.what}</p>
  <a class="finger surface flex h-11 items-center self-start rounded-full px-4.5 font-medium" href={store} target="_blank" rel="noopener noreferrer">{t.extension.install}</a>
  <p class="text-13 text-muted">{t.extension.learn}</p>
</SettingsCard>
