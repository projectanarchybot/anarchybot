<script lang="ts">
  import type { Changes } from '../lib/protocol'
  import { t } from '../lib/texts'
  import ChangeMeter from '../ui/ChangeMeter.svelte'
  import Icon from '../ui/Icon.svelte'

  type Props = { changes: Changes; added: number; removed: number; onopen: () => void }
  let { changes, added, removed, onopen }: Props = $props()

  const FEW = 4
</script>

<section class="flex min-h-0 flex-col gap-3.5 rounded-[20px] border border-line bg-panel p-4.5">
  <header class="flex items-center gap-3">
    <h2 class="flex-1 text-15 font-semibold">{t.changes}</h2>
    <span class="flex h-6.5 min-w-0 items-center gap-1.5 rounded-full bg-field px-2.5 text-12 font-medium">
      <Icon name="gitBranch" size={14} class="text-muted" />
      <span class="truncate">{changes.branch}</span>
    </span>
  </header>
  <div class="flex items-end gap-3 text-34 font-semibold tabular-nums">
    <span class="text-green-ink">+{added}</span>
    <span class="text-red-ink">−{removed}</span>
    <span class="flex-1 text-right text-13 font-normal tracking-normal text-muted">{t.files(changes.files.length)}</span>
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
  <button type="button" class="h-10 flex-none rounded-full border border-line bg-panel font-medium" onclick={onopen}>{t.seeCode}</button>
</section>
