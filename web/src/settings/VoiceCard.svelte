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
  import SettingsCard from './SettingsCard.svelte'

  const app = useApp()
  let open = $state(false)
</script>

<!-- Absent where the server cannot hear and speak. -->
{#if app.voice}
  <SettingsCard group="voz">
    <div class="flex items-center gap-3">
      <p class="min-w-0 flex-1 text-muted">{app.voice === 'on' ? t.voice.on : t.voice.off}</p>
      <Button class="h-11 px-4.5" onclick={() => (open = true)}>{app.voice === 'on' ? t.voice.manage : t.voice.turnOn}</Button>
    </div>
    {#if app.voice === 'on'}
      {#await voiceRows() then { default: VoiceRows }}<VoiceRows />{/await}
    {/if}
  </SettingsCard>
{/if}
{#if open}
  {#await voiceDialog() then { default: VoiceDialog }}<VoiceDialog onclose={() => (open = false)} />{/await}
{/if}
