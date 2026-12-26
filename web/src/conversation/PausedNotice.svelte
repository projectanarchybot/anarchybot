<script lang="ts">
  import PlaceRow from '../anywhere/PlaceRow.svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'

  /** Said where one writes while every bot is paused: what is sent waits. */
  const app = useApp()
  const asking = new Asking()
  const words = $derived(t.care.paused)
</script>

{#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
<div role="status">
  <ul>
    <PlaceRow title={words.title} detail={words.detail}>
      {#snippet start()}<Icon name={more.pause} size={24} color="orange" />{/snippet}
      {#snippet end()}
        {#if app.owns}
          <Button class="h-11 px-4" aria-busy={asking.busy} onclick={() => void asking.run(() => app.ask({ type: 'setBotsPaused', paused: false }))}>
            {words.resume}
          </Button>
        {/if}
      {/snippet}
    </PlaceRow>
  </ul>
</div>
