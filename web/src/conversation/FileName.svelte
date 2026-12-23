<script lang="ts">
  import type { FileChange } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Tag from '../ui/Tag.svelte'

  type Props = { file: FileChange }
  let { file }: Props = $props()

  const title = $derived(file.from ? `${file.path} (${t.renamedFrom(file.from)})` : file.path)
</script>

<span class="min-w-0 flex-1 truncate" {title}>
  {file.path}
  {#if file.from}<span class="text-muted">({t.renamedFrom(file.from)})</span>{/if}
</span>
{#if file.deleted}<Tag tone="orange">{t.deletedFile}</Tag>{/if}
