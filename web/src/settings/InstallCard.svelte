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
  // Where the browser offers nothing and this device has no app to download, there is no card:
  // nothing is ever to be done by hand in its place.
  const phone = $derived(!isIphone && (links?.android || links?.iphone) ? links : undefined)
  const shown = $derived(install.installed || install.offered || phone !== undefined)
</script>

{#if shown}
  <SettingsCard group="instalar">
    <p class="text-muted">{install.installed ? t.notices.installed : t.notices.installText}</p>
    {#if !install.installed && install.offered}
      <Button class="h-10 w-full px-4.5 max-mid:h-11" onclick={() => void install.ask()}>{t.notices.install}</Button>
    {/if}
    {#if phone}
      <Button class="h-10 w-full px-4.5 max-mid:h-11" onclick={() => (showing = true)}>{t.notices.phoneApp}</Button>
    {/if}
  </SettingsCard>
{/if}
{#if showing && phone}
  {#await phoneAppDialog() then { default: PhoneAppDialog }}
    <PhoneAppDialog links={phone} onclose={() => (showing = false)} />
  {/await}
{/if}
