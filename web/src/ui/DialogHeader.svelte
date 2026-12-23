<script lang="ts">
  import { narrow } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import GrabHandle from './GrabHandle.svelte'
  import IconButton from './IconButton.svelte'

  type Props = { title: string; id: string; onclose: () => void }
  let { title, id, onclose }: Props = $props()
</script>

{#if narrow.current}<GrabHandle />{/if}
<header class="flex flex-none items-center gap-3 px-6 pt-5.5 pb-4 max-mid:px-5 max-mid:pt-3.5 max-mid:pb-3.5">
  <h2 class="min-w-0 flex-1 text-20 font-semibold max-mid:text-22" {id}>{title}</h2>
  <IconButton icon="x" label={t.close} look="outline" size={narrow.current ? 44 : 40} onclick={onclose} />
</header>
