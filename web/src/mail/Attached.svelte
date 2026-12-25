<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { latest } from '../lib/latest.svelte'
  import { later } from '../lib/lazy'
  import { t } from '../lib/page-texts'
  import type { MailFile, MailMessage } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'
  import RowMenu from '../ui/RowMenu.svelte'
  import FileRow from './FileRow.svelte'
  import { kindOf } from './kinds'

  /** The files that came with a message. None is asked of the e-mail server before it is opened or kept. */
  let { message }: { message: MailMessage } = $props()

  const readingDialog = later(() => import('../conversation/FileDialog.svelte'))
  const pictureDialog = later(() => import('./Picture.svelte'))
  const app = useApp()
  const keeping = new Asking()
  const shelf = latest(() => (app.participates ? () => app.ask({ type: 'files' }) : undefined))

  let opened = $state.raw<MailFile>()
  let kept = $state(false)

  const address = (file: MailFile) => `/mail-files?${new URLSearchParams({ id: message.id, part: file.part })}`
  const folders = $derived(shelf.value?.folders ?? [])

  async function keep(file: MailFile, folderId?: string) {
    kept = false
    kept = await keeping.run(() => app.ask({ type: 'keepMailFile', id: message.id, part: file.part, folderId }))
  }
</script>

<ul class="flex flex-col gap-2">
  {#each message.files as file (file.part)}
    {const kind = $derived(kindOf(file.name))}
    <FileRow name={file.name} bytes={file.bytes} note={file.program ? t.mailPage.program : undefined}>
      {#snippet end()}
        {#if app.participates}
          {#if folders.length > 0}
            <RowMenu
              label={t.mailPage.keepFile(file.name)}
              icon={more.download}
              size={44}
              items={[
                { name: t.folders.none, chosen: () => void keep(file) },
                ...folders.map((one) => ({ name: one.name, icon: 'folder' as const, chosen: () => void keep(file, one.id) })),
              ]}
            />
          {:else}
            <IconButton icon={more.download} label={t.mailPage.keepFile(file.name)} size={44} onclick={() => void keep(file)} />
          {/if}
        {/if}
        <!-- A program is only kept: nothing here opens it. -->
        {#if !file.program && kind === 'pdf'}
          <a class="inline-flex h-11 items-center rounded-full px-4 font-medium surface" href={address(file)} download={file.name}>{t.conversing.open}</a>
        {:else if !file.program && kind !== 'other'}
          <button type="button" class="h-11 rounded-full px-4 font-medium surface" onclick={() => (opened = file)}>{t.conversing.open}</button>
        {/if}
      {/snippet}
    </FileRow>
  {/each}
</ul>
{#if keeping.failure}<Alert>{keeping.failure}</Alert>{/if}
{#if kept}<p class="text-13 text-muted" role="status">{t.mailPage.keptFile}</p>{/if}

{#if opened && kindOf(opened.name) === 'image'}
  {#await pictureDialog() then { default: Picture }}
    <Picture name={opened.name} src={address(opened)} onclose={() => (opened = undefined)} />
  {/await}
{:else if opened}
  {#await readingDialog() then { default: FileDialog }}
    <FileDialog name={opened.name} url={address(opened)} title={opened.name} onclose={() => (opened = undefined)} />
  {/await}
{/if}
