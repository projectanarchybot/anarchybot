<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { fileSize } from '../lib/page-format'
  import type { Attachment } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import IconButton from '../ui/IconButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'

  type Props = {
    attachments: Attachment[]
    onremove: (id: string) => void
    /** For fingers: the size under the name, and more room to press. */
    roomy?: boolean
  }
  let { attachments, onremove, roomy = false }: Props = $props()

  const app = useApp()
</script>

{#if attachments.length > 0}
  <ul class={['flex flex-col overflow-y-auto', roomy ? 'gap-4' : 'gap-3']}>
    {#each attachments as attachment (attachment.id)}
      {const picture = $derived(attachment.kind === 'image')}
      <li class={['flex items-center', roomy ? 'gap-3' : 'gap-2.5']}>
        <IconTile icon={picture ? 'image' : more.fileText} tone={picture ? 'blue' : 'violet'} size={roomy ? 40 : 36} />
        <div class={['flex min-w-0 flex-1', roomy ? 'flex-col' : 'items-center gap-2.5']}>
          <!-- Only a picture is shown by the browser; anything else is downloaded. -->
          <a
            class="min-w-0 flex-1 truncate hover:underline"
            href="/files/{attachment.id}"
            title={attachment.name}
            target={picture ? '_blank' : undefined}
            rel="noopener"
            download={picture ? undefined : attachment.name}>{attachment.name}</a
          >
          <span class="text-13 text-muted tabular-nums">{fileSize(attachment.bytes)}</span>
        </div>
        {#if app.participates}
          <IconButton
            icon="x"
            label={t.takeOut(attachment.name)}
            size={roomy ? 44 : 28}
            iconSize={roomy ? 18 : 14}
            onclick={() => onremove(attachment.id)}
          />
        {/if}
      </li>
    {/each}
  </ul>
{/if}
