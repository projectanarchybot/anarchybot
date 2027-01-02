<script lang="ts">
  import { install } from '../lib/install.svelte'
  import { lazy } from '../lib/lazy'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import { installing } from './installing.svelte'
  import SettingsCard from './SettingsCard.svelte'

  const phoneAppDialog = lazy(() => import('./PhoneAppDialog.svelte'))

  let showing = $state(false)
  $effect(() => installing.look())
  const phone = $derived(installing.phone)
</script>

{#if installing.card}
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
