<script lang="ts">
  import type { Changes } from '../lib/protocol'
  import { t } from '../lib/texts'
  import Button from '../ui/Button.svelte'
  import ChangeMeter from '../ui/ChangeMeter.svelte'
  import Icon from '../ui/Icon.svelte'
  import LineCount from '../ui/LineCount.svelte'
  import Tag from '../ui/Tag.svelte'

  type Props = { changes: Changes; added: number; removed: number; onopen: () => void }
  let { changes, added, removed, onopen }: Props = $props()

  const FEW = 4
</script>

<section class="flex min-h-0 flex-col gap-3.5 rounded-[20px] surface p-4.5">
  <header class="flex items-center gap-3">
    <h2 class="flex-1 text-15 font-semibold">{t.changes}</h2>
    <Tag>
      <Icon name="gitBranch" size={14} class="text-muted" />
      <span class="truncate">{changes.branch}</span>
    </Tag>
  </header>
  <div class="flex items-end">
    <LineCount {added} {removed} class="gap-3 text-34 font-semibold" />
    <span class="flex-1 text-right text-13 text-muted">{t.files(changes.files.length)}</span>
  </div>
  <ul class="flex flex-col gap-2">
    {#each changes.files.slice(0, FEW) as file (file.path)}
      <li class="flex items-center gap-2 text-13">
        <Icon name="fileCode" size={16} class="text-muted" />
        <span class="min-w-0 flex-1 truncate" title={file.path}>{file.path}</span>
        <ChangeMeter added={file.added} removed={file.removed} />
      </li>
    {/each}
  </ul>
  <Button onclick={onopen}>{t.seeCode}</Button>
</section>
