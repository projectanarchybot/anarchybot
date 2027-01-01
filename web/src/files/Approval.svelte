<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { FileEntry, TextFile, Workspace } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import Tag from '../ui/Tag.svelte'
  import TextDialog from '../ui/TextDialog.svelte'
  import { authorName, ICONS, titleOf } from './describe'

  /** `read` is the version on screen, which is the one a yes is said to. */
  type Props = { workspace: Workspace; file: FileEntry; read: Pick<TextFile, 'approval' | 'version'>; onread: () => void; onchanged: () => void }
  let { workspace, file, read, onread, onchanged }: Props = $props()

  const app = useApp()
  const doing = new Asking()
  let adjusting = $state(false)

  const approval = $derived(read.approval!)
  const who = $derived(approval.by ? authorName(app, workspace, approval.by.person, approval.by.agent) : '')
  const mine = $derived(approval.mine && app.participates)

  async function act(work: () => Promise<unknown>) {
    await doing.run(work)
    // Refused too: whoever said yes to what had changed is shown what it is now.
    onchanged()
  }

  const approve = () => act(() => app.ask({ type: 'approveFile', fileId: file.id, seq: read.version }))
  const drop = () => act(() => app.ask({ type: 'dropApproval', fileId: file.id }))

  function adjust(note: string) {
    adjusting = false
    void act(() => app.ask({ type: 'askAdjustment', fileId: file.id, note }))
  }
</script>

<!-- A document that has to be approved: what waits, for whom, and what everybody sees until then. -->
{#if approval.waits}
  <section class="mx-4 mb-3 flex flex-none flex-col gap-3 rounded-[20px] border border-line bg-card p-4 max-mid:mx-3" aria-label={t.approval.ask}>
    <div class="flex items-center gap-3">
      <IconTile icon={ICONS[file.extension === 'slides' ? 'slides' : 'text'].icon} tone="blue" size={36} />
      <div class="min-w-0 flex-1">
        <p class="truncate text-15 font-semibold">{titleOf(file.name)}</p>
        <p class="truncate text-13 text-muted">{t.approval.version(approval.version, who)}</p>
      </div>
      <Tag tone={mine ? 'orange' : 'field'}>{mine ? t.approval.waitsYou : t.approval.waits}</Tag>
    </div>
    {#if approval.note}<p class="text-13">{t.approval.asked(approval.note)}</p>{/if}
    {#if doing.failure}<Alert>{doing.failure}</Alert>{/if}
    <div class="flex flex-wrap items-center gap-2">
      {#if mine}
        <Button look="strong" class="h-11 px-4" disabled={doing.busy} onclick={() => void approve()}>{t.approval.approve}</Button>
        <Button class="h-11 px-4" disabled={doing.busy} onclick={() => (adjusting = true)}>{t.approval.adjust}</Button>
      {/if}
      <Button look="quiet" class="h-11 px-3" onclick={onread}>{t.approval.read}</Button>
    </div>
    <p class="text-13 text-muted">{t.approval.until(approval.version - 1)}</p>
  </section>
{:else}
  <div class="flex flex-none flex-wrap items-center gap-x-2 px-5 pb-2 text-13 text-muted max-mid:px-4">
    <p class="min-w-0 flex-1">{t.approval.approved(approval.version)}</p>
    {#if mine}<Button look="quiet" class="h-11 px-3" disabled={doing.busy} onclick={() => void drop()}>{t.approval.drop}</Button>{/if}
    {#if doing.failure}<Alert class="basis-full">{doing.failure}</Alert>{/if}
  </div>
{/if}

{#if adjusting}
  <TextDialog title={t.approval.adjust} label={t.approval.what} text="" submitLabel={t.approval.send} onclose={() => (adjusting = false)} onsave={adjust} />
{/if}
