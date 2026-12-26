<script lang="ts">
  import { t } from '../lib/page-texts'
  import SettingsCard from './SettingsCard.svelte'
</script>

<SettingsCard group="extensao">
  <p class="text-13 text-muted">{t.extension.what}</p>
  <ol class="flex list-decimal flex-col gap-1.5 pl-4.5 text-13">
    {#each t.extension.steps as step (step)}
      <li>{step}</li>
    {/each}
  </ol>
  <p class="text-13 text-muted">{t.extension.learn}</p>
</SettingsCard>
