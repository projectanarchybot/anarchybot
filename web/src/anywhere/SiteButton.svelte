<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'

  /** Opens the site of the account, once the server says where it is. */
  const app = useApp()
  let site = $state<string>()
  onMount(() => void app.ask({ type: 'places' }).then((places) => (site = places.account?.site), () => {}))
</script>

{#if site}
  <Button class="h-10 w-full px-4.5 max-mid:h-11" onclick={() => location.assign(site ?? '')}>{t.door.site}</Button>
{/if}
