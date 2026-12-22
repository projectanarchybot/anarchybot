<script lang="ts">
  import { fileSize } from '../lib/format'
  import type { Attachment } from '../lib/protocol'
  import { t } from '../lib/texts'
  import IconButton from '../ui/IconButton.svelte'
  import IconTile from '../ui/IconTile.svelte'

  type Props = { attachments: Attachment[]; onadd?: () => void }
  let { attachments, onadd }: Props = $props()
</script>

<section class="flex min-h-[70px] flex-col gap-3 rounded-[20px] surface p-4.5">
  <header class="flex flex-none items-center">
    <h2 class="flex-1 text-15 font-semibold">{t.attachments}</h2>
    <IconButton icon="plus" label={t.attach} look="field" size={32} iconSize={16} disabled={!onadd} onclick={onadd} />
  </header>
  {#if attachments.length > 0}
    <ul class="flex flex-col gap-3 overflow-y-auto">
      {#each attachments as attachment (attachment.id)}
        {const picture = $derived(attachment.kind === 'image')}
        <li class="flex items-center gap-2.5">
          <IconTile icon={picture ? 'image' : 'fileText'} tone={picture ? 'blue' : 'violet'} />
          <span class="min-w-0 flex-1 truncate" title={attachment.name}>{attachment.name}</span>
          <span class="text-13 text-muted tabular-nums">{fileSize(attachment.bytes)}</span>
        </li>
      {/each}
    </ul>
  {/if}
</section>
