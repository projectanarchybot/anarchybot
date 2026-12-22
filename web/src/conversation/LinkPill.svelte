<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { now } from '../lib/clock.svelte'
  import { t } from '../lib/texts'
  import Icon from '../ui/Icon.svelte'
  import Pill from '../ui/Pill.svelte'

  const app = useApp()
</script>

{#if app.link.state === 'offline'}
  {@const seconds = Math.max(0, Math.ceil((app.link.retryAt - now()) / 1000))}
  <Pill top={t.pill.retryIn(seconds)} bottom={t.pill.offline}>
    {#snippet lead()}
      <span class="flex size-10 flex-none items-center justify-center rounded-full bg-pill-orange-soft text-pill-orange">
        <Icon name="wifiOff" size={20} />
      </span>
    {/snippet}
  </Pill>
{:else if app.justBack}
  <Pill top={t.pill.nothingLost} bottom={t.pill.online}>
    {#snippet lead()}
      <span class="flex size-10 flex-none items-center justify-center rounded-full bg-pill-green-soft text-pill-green">
        <Icon name="wifi" size={20} />
      </span>
    {/snippet}
  </Pill>
{/if}
