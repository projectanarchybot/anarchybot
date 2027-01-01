<script module lang="ts">
  import { lazy } from '../lib/lazy'

  const voiceDialog = lazy(() => import('../voice/VoiceDialog.svelte'))
</script>

<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import SettingRow from './SettingRow.svelte'

  const app = useApp()
  let open = $state(false)
  const note = $derived(app.voice !== 'on' ? t.voice.off : narrow.current ? t.voice.readyShort : t.voice.ready)
</script>

<!-- Absent where the server cannot hear and speak. -->
{#if app.voice}
  <SettingRow name="voz" title={t.settingsPage.groups.voz} {note}>
    {#snippet end()}
      <Button class="h-11 px-4.5" onclick={() => (open = true)}>{app.voice === 'on' ? t.voice.manage : t.voice.turnOn}</Button>
    {/snippet}
  </SettingRow>
{/if}
{#if open}
  {#await voiceDialog() then { default: VoiceDialog }}<VoiceDialog onclose={() => (open = false)} />{/await}
{/if}
