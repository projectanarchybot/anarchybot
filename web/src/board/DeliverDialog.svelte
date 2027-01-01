<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { fileSize } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { Item } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'

  /** `documents` are the ids of the files handed in, already kept as documents of the person. */
  type Props = { sending: Asking; onclose: () => void; onsave: (text: string, documents: string[]) => void }
  let { sending, onclose, onsave }: Props = $props()

  const app = useApp()
  const keeping = new Asking()

  let text = $state('')
  let files = $state.raw<{ item: Item; name: string; bytes: number }[]>([])
  let chooser = $state<HTMLInputElement>()

  async function keep(chosen: FileList) {
    for (const file of chosen) {
      await keeping.run(async () => {
        const item = await app.keepFile(file)
        files = [...files, { item, name: file.name, bytes: file.size }]
      })
    }
  }
</script>

<Dialog title={t.board.team.deliverTitle} submitLabel={t.board.team.deliver} busy={keeping.busy} {sending} {onclose} onsubmit={() => text.trim() !== '' && onsave(text.trim(), files.map((file) => file.item.id))}>
  <div class="flex flex-col gap-3">
    <textarea class="control min-h-24 resize-y py-3.5 max-mid:text-16" aria-label={t.board.team.deliverWhat} placeholder={t.board.team.deliverWhat} maxlength={2000} required data-autofocus bind:value={text}></textarea>
    {#each files as file (file.item.id)}
      <div class="flex items-center gap-3">
        <span class="min-w-0 flex-1 truncate">{file.name} <span class="text-13 text-muted">{fileSize(file.bytes)}</span></span>
        <IconButton icon="x" label={t.form.removeConfirm(file.name)} size={44} onclick={() => (files = files.filter((one) => one !== file))} />
      </div>
    {/each}
    {#if keeping.failure}<Alert>{keeping.failure}</Alert>{/if}
    <input
      bind:this={chooser}
      class="hidden"
      type="file"
      multiple
      aria-hidden="true"
      tabindex="-1"
      onchange={(event) => {
        const input = event.currentTarget
        if (input.files) void keep(input.files).then(() => (input.value = ''))
      }}
    />
    <Button class="flex h-11 items-center gap-2 self-start px-4.5" aria-busy={keeping.busy} onclick={() => chooser?.click()}>
      <Icon name="plus" size={16} />{t.board.team.addFile}
    </Button>
  </div>
</Dialog>
