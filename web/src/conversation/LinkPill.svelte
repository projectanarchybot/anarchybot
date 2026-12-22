<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { now } from '../lib/clock.svelte'
  import { t } from '../lib/texts'
  import IconTile from '../ui/IconTile.svelte'
  import Pill from '../ui/Pill.svelte'

  const app = useApp()
</script>

{#if app.link.state === 'offline'}
  {const seconds = $derived(Math.max(0, Math.ceil((app.link.retryAt - now()) / 1000)))}
  <Pill title={t.pill.offline} detail={t.pill.retryIn(seconds)}>
    {#snippet lead()}<IconTile icon="wifiOff" tone="pillOrange" size={40} round />{/snippet}
  </Pill>
{:else if app.justBack}
  <Pill title={t.pill.online} detail={t.pill.nothingLost}>
    {#snippet lead()}<IconTile icon="wifi" tone="pillGreen" size={40} round />{/snippet}
  </Pill>
{/if}
