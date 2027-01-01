<script module lang="ts">
  import { lazy } from '../lib/lazy'

  const voiceDialog = lazy(() => import('../voice/VoiceDialog.svelte'))
  // Only where the voice is on.
  const voiceRows = lazy(() => import('./VoiceRows.svelte'))
</script>

<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import SettingRow from './SettingRow.svelte'

  const app = useApp()
  let open = $state(false)
</script>

<!-- Absent where the server cannot hear and speak. -->
{#if app.voice}
  <SettingRow name="voz" title={t.settingsPage.groups.voz} note={app.voice === 'on' ? t.voice.on : t.voice.off}>
    {#snippet end()}
      <Button class="h-11 px-4.5" onclick={() => (open = true)}>{app.voice === 'on' ? t.voice.manage : t.voice.turnOn}</Button>
    {/snippet}
    {#if app.voice === 'on'}
      {#await voiceRows() then { default: VoiceRows }}<VoiceRows />{/await}
    {/if}
  </SettingRow>
{/if}
{#if open}
  {#await voiceDialog() then { default: VoiceDialog }}<VoiceDialog onclose={() => (open = false)} />{/await}
{/if}
