<!-- The meeting being noted, while the person looks at something else. -->
<script lang="ts">
  import { stopwatch } from '../lib/format'
  import { t } from '../lib/page-texts'
  import { conversationHref } from '../lib/route'
  import IconButton from '../ui/IconButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import Pill from '../ui/Pill.svelte'
  import type { NotingSession } from './session.svelte'
  import { notingTitle } from './title'

  let { noting }: { noting: NotingSession } = $props()
</script>

<Pill title={notingTitle(noting)} detail={stopwatch(noting.time)}>
  {#snippet lead()}<IconTile icon="mic" tone="pillOrange" size={40} />{/snippet}
  {#snippet end()}
    <span class="flex text-white">
      {#if noting.state === 'listening'}
        <IconButton icon={more.pause} label={t.noting.pause} size={44} onclick={() => noting.pause()} />
      {/if}
      <IconButton icon={more.chevronRight} label={t.noting.back} size={44} href={conversationHref(noting.conversationId)} />
    </span>
  {/snippet}
</Pill>
