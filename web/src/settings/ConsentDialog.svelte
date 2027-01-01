<script lang="ts">
  import { fileSize } from '../lib/page-format'
  import type { ToolInfo, ToolOffer } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Dialog from '../ui/Dialog.svelte'
  import Icon from '../ui/Icon.svelte'
  import type { IconSource } from '../ui/icons'
  import { more } from '../ui/moreIcons'

  /** One of the list to install, or one installed to bring up to date. */
  type Props = { tool: ToolOffer | ToolInfo; onyes: (tool: ToolOffer | ToolInfo) => void; onclose: () => void }
  let { tool, onyes, onclose }: Props = $props()

  const words = $derived(t.otherTools)
  const offered = $derived('bytes' in tool)
  const release = $derived('bytes' in tool ? { bytes: tool.bytes, version: undefined, summed: true } : tool.newer)
  const size = $derived(release?.bytes === undefined ? (release?.version ?? '') : fileSize(release.bytes))
</script>

{#snippet line(icon: IconSource, title: string, note: string)}
  <li class="flex min-h-13 items-center gap-3">
    <Icon name={icon} class="flex-none text-muted" />
    <span class="flex min-w-0 flex-col">
      <span class="font-semibold">{title}</span>
      <span class="text-13 text-muted">{note}</span>
    </span>
  </li>
{/snippet}

<!-- Nothing is downloaded before this yes. -->
<Dialog
  title={offered ? words.installTitle(tool.name) : words.updateTitle(tool.name)}
  submitLabel={offered ? words.install : words.update}
  {onclose}
  onsubmit={() => onyes(tool)}
>
  <div class="flex flex-col gap-3.5">
    <ul class="flex flex-col">
      {@render line(more.download, size, words.from(tool.from ?? ''))}
      {#if tool.licence}{@render line(more.scale, tool.licence, words.freeToUse)}{/if}
      {@render line('folder', words.folder, words.folderNote)}
    </ul>
    {#if release && !release.summed}
      <p class="flex items-start gap-2.5 rounded-2xl bg-orange-soft p-3.5 text-13 text-orange-ink">
        <Icon name={more.triangleAlert} class="flex-none" />{words.noSum}
      </p>
    {/if}
  </div>
</Dialog>
