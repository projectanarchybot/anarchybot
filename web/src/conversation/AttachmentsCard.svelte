<script module lang="ts">
  import { later } from '../lib/lazy'

  // Only for a conversation that has files.
  const list = later(() => import('./AttachmentList.svelte'))
</script>

<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { Attachment } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import IconButton from '../ui/IconButton.svelte'

  type Props = { attachments: Attachment[]; onadd?: () => void; onremove: (id: string) => void }
  let { attachments, onadd, onremove }: Props = $props()

  const app = useApp()
</script>

<section class="flex min-h-[70px] flex-col gap-3 rounded-[20px] surface p-4.5">
  <header class="flex flex-none items-center">
    <h2 class="flex-1 text-15 font-semibold">{t.attachments}</h2>
    {#if app.participates}
      <IconButton icon="plus" label={t.attach} look="field" size={32} iconSize={16} disabled={!onadd} onclick={onadd} />
    {/if}
  </header>
  {#if attachments.length > 0}
    {#await list() then { default: AttachmentList }}<AttachmentList {attachments} {onremove} />{/await}
  {/if}
</section>
