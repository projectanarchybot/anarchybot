<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { SkillFile } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import { lookOfFile, MOST_FILE_BYTES, MOST_FILES } from './drafts'

  /** `known` says the name and size of every id the skill may have, and grows with what is sent. */
  type Props = { ids: string[]; known: SkillFile[]; onsent: (file: SkillFile) => void }
  let { ids = $bindable(), known, onsent }: Props = $props()

  const app = useApp()
  const sending = new Asking()

  let picker = $state<HTMLInputElement>()
  let over = $state(false)

  const files = $derived(ids.flatMap((id) => known.find((one) => one.id === id) ?? []))

  async function send(picked: File[]) {
    over = false
    for (const file of picked) {
      const bytes = files.reduce((sum, one) => sum + one.bytes, file.size)
      if (ids.length >= MOST_FILES || bytes > MOST_FILE_BYTES) {
        over = true
        return
      }
      const sent = await app.keepSkillFile(file)
      onsent(sent)
      ids = [...ids, sent.id]
    }
  }

  function picked() {
    const chosen = [...(picker?.files ?? [])]
    // The same file may be chosen again.
    if (picker) picker.value = ''
    void sending.run(() => send(chosen))
  }
</script>

<section class="flex flex-col gap-2" aria-label={t.skills.files}>
  {#if files.length > 0}
    <ul class="flex flex-col gap-2">
      {#each files as file (file.id)}
        {const look = $derived(lookOfFile(file.name))}
        <li class="flex min-h-14.5 items-center gap-3 rounded-[18px] bg-field py-1.5 pr-2 pl-4">
          <IconTile icon={more.fileText} tone={look.tone} size={32} />
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="truncate font-medium">{file.name}</span>
            <span class="text-13 text-muted">{look.fills ? t.skills.fillsCopy : t.skills.onlyReads}</span>
          </span>
          <IconButton icon="x" label={t.skills.takeFile(file.name)} size={40} iconSize={16} onclick={() => (ids = ids.filter((id) => id !== file.id))} />
        </li>
      {/each}
    </ul>
  {/if}
  {#if over}<Alert>{t.skills.filesFull(MOST_FILES, MOST_FILE_BYTES / 1024 / 1024)}</Alert>{/if}
  {#if sending.failure}<Alert>{sending.failure}</Alert>{/if}
  <Button class="flex h-11 w-full items-center justify-center gap-2" aria-busy={sending.busy} onclick={() => picker?.click()}>
    <Icon name="paperclip" size={16} />{t.skills.addFile}
  </Button>
  <input class="hidden" type="file" multiple aria-label={t.skills.addFile} bind:this={picker} onchange={picked} />
</section>
