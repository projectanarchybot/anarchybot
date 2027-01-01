<script module lang="ts">
  import { later } from '../lib/lazy'

  // Only once someone opens one.
  const fileDialog = later(() => import('./FileDialog.svelte'))
</script>

<script lang="ts">
  import { isSound } from '../lib/media'
  import { t } from '../lib/page-texts'
  import type { Attachment } from '../lib/protocol'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import DownloadAll from './DownloadAll.svelte'
  import Sound from './Sound.svelte'

  /** `all` is where they are all fetched from at once. */
  type Props = { files: Attachment[]; all: string }
  let { files, all }: Props = $props()

  let opened = $state.raw<Attachment>()
  let listed = $state<string>()

  const titleOf = (file: Attachment) => file.name.replace(/\.(md|csv|txt|docx|xlsx|pdf|png|jpg|gif|webp)$/, '')
  /** Sheets are green. */
  const toneOf = (file: Attachment) => (/\.(csv|xlsx)$/.test(file.name) ? 'green' : 'violet')
</script>

<!-- What a bot made, under the answer that made it, and where it came from. -->
{#each files as file (file.id)}
  {const sources = $derived(file.made?.sources ?? [])}
  <!-- A picture brought from the web is kept by the server: the browser asks nobody else. -->
  {#if file.kind === 'image'}
    <a class="block max-w-[500px] self-start" href="/files/{file.id}" target="_blank" rel="noopener">
      <img class="max-h-90 max-w-full rounded-[14px] bg-field" src="/files/{file.id}" alt={titleOf(file)} loading="lazy" />
    </a>
  {/if}
  <div class="flex min-h-18 items-center gap-3.5 rounded-[20px] border border-line px-4 py-2 max-mid:gap-2.5 max-mid:px-3">
    <IconTile icon={more.fileText} tone={toneOf(file)} size={40} />
    <p class="flex min-w-0 flex-1 flex-col">
      <strong class="truncate font-semibold">{titleOf(file)}</strong>
      <span class="truncate text-13 text-muted">{file.made?.detail}</span>
    </p>
    <!-- A picture is already in sight, and a sound plays just below. -->
    {#if file.kind !== 'image' && !isSound(file.name)}<Button class="h-11 px-4.5" onclick={() => (opened = file)}>{t.made.open}</Button>{/if}
    <IconButton icon={more.download} label={t.made.save(titleOf(file))} look="field" size={44} href="/files/{file.id}" />
  </div>
  {#if isSound(file.name)}<Sound {file} />{/if}
  {#if sources.length > 0}
    <button type="button" class="finger flex items-center gap-2 self-start text-13 text-muted" aria-expanded={listed === file.id} onclick={() => (listed = listed === file.id ? undefined : file.id)}>
      <Icon name={more.link} size={16} />{t.made.from(sources.length)}
    </button>
    {#if listed === file.id}
      <ul class="flex flex-col gap-1 pl-6 text-13">
        {#each sources as source, at (at)}
          <li><a class="text-blue-ink underline [overflow-wrap:anywhere]" href={source.url} target="_blank" rel="noopener noreferrer">{source.title}</a></li>
        {/each}
      </ul>
    {/if}
  {/if}
{/each}
<DownloadAll count={files.length} href={all} />
{#if opened}
  {#await fileDialog() then { default: FileDialog }}<FileDialog name={opened.name} url="/files/{opened.id}" title={titleOf(opened)} onclose={() => (opened = undefined)} />{/await}
{/if}
