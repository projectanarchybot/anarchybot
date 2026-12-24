<script lang="ts">
  import { narrow } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import GrabHandle from './GrabHandle.svelte'
  import IconButton from './IconButton.svelte'
  import { more } from './moreIcons'

  type Props = {
    title: string
    id: string
    onclose: () => void
    /** Goes back a step, from the left of the title. */
    onback?: () => void
  }
  let { title, id, onclose, onback }: Props = $props()
</script>

{#if narrow.current}<GrabHandle />{/if}
<header class={['flex flex-none items-center pr-6 pt-5.5 pb-4 max-mid:pr-5 max-mid:pt-3.5 max-mid:pb-3.5', onback ? 'gap-2 pl-3.5' : 'gap-3 pl-6 max-mid:pl-5']}>
  {#if onback}<IconButton icon={more.arrowLeft} label={t.back} size={44} iconSize={20} onclick={onback} />{/if}
  <h2 class="min-w-0 flex-1 text-20 font-semibold max-mid:text-22" {id}>{title}</h2>
  <IconButton icon="x" label={t.close} look="outline" size={narrow.current ? 44 : 40} onclick={onclose} />
</header>
