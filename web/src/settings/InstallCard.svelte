<script lang="ts">
  import { install, isIphone } from '../lib/install.svelte'
  import { lazy } from '../lib/lazy'
  import { t } from '../lib/page-texts'
  import type { PhoneInstall } from '../lib/protocol'
  import Button from '../ui/Button.svelte'
  import SettingsCard from './SettingsCard.svelte'

  const phoneAppDialog = lazy(() => import('./PhoneAppDialog.svelte'))

  // Offered only where there is something for a phone to open. A server that does not say has nothing.
  let links = $state.raw<PhoneInstall>()
  let showing = $state(false)
  $effect(() => {
    fetch('/app/android/install')
      .then((said) => (said.ok ? (said.json() as Promise<PhoneInstall>) : undefined))
      .then((said) => (links = said))
      .catch(() => undefined)
  })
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
  {#if links?.android || links?.iphone}
    <Button class="h-10 w-full px-4.5 max-mid:h-11" onclick={() => (showing = true)}>{t.notices.phoneApp}</Button>
  {/if}
</SettingsCard>
{#if showing && links}
  {#await phoneAppDialog() then { default: PhoneAppDialog }}
    <PhoneAppDialog {links} onclose={() => (showing = false)} />
  {/await}
{/if}
