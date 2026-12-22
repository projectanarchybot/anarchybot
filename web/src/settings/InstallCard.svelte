<script lang="ts">
  import { install, isIphone } from '../lib/install.svelte'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import SettingsCard from './SettingsCard.svelte'
</script>

<SettingsCard group="instalar">
  <p class="text-muted">{install.installed ? t.notices.installed : t.notices.installText}</p>
  {#if !install.installed}
    {#if install.offered}
      <Button class="h-10 w-full px-4.5 max-mid:h-11" onclick={() => void install.ask()}>{t.notices.install}</Button>
    {:else}
      <!-- A browser that offers nothing to a page still installs from its own menu. -->
      <p class="text-13 text-muted">{isIphone ? t.notices.installIphone : t.notices.installMenu}</p>
    {/if}
  {/if}
</SettingsCard>
