<script lang="ts">
  import type { Attachment } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import { isSound, stemOf } from '../lib/media'
  import Icon from '../ui/Icon.svelte'
  import DownloadAll from './DownloadAll.svelte'
  import Sound from './Sound.svelte'

  /**
   * The photos, videos, sounds and PDFs that went with a message, seen without being downloaded. `all` is where they
   * all are fetched from at once.
   */
  let { files, all }: { files: Attachment[]; all: string } = $props()

  const photos = $derived(files.filter((one) => one.kind === 'image'))
  const papers = $derived(files.filter((one) => one.pages !== undefined || /\.pdf$/i.test(one.name)))
  const videos = $derived(files.filter((one) => /\.(mp4|mov|webm)$/i.test(one.name)))
  /** A HEIC photo of which no copy this browser shows went along. */
  const unshown = $derived(files.filter((one) => /\.hei[cf]$/i.test(one.name) && !photos.some((photo) => stemOf(photo.name) === stemOf(one.name))))
  /** The lines that stand for the words of a first page. */
  const LINES = [70, 80, 80, 56, 80, 76, 46]
  const TILES = [
    { color: 'blue', ground: 'bg-blue-soft' },
    { color: 'green', ground: 'bg-green-soft' },
    { color: 'orange', ground: 'bg-orange-soft' },
  ] as const
  /** The photos that would not open, which keep their place under their tile. */
  let broken = $state<string[]>([])
</script>

{#each papers as paper (paper.id)}
  <div class="flex max-w-full items-start gap-3.5">
    <!-- A drawing of a page: the file runs under a policy that lets no page inside this one draw it. -->
    <span class="flex h-43 w-33 flex-none flex-col gap-2 rounded-xl border border-line bg-paper p-3.5" aria-hidden="true">
      {#each LINES as width, index (index)}
        <span class={['rounded-xs', index === 0 ? 'h-2.5 bg-paper-title' : 'h-1.5 bg-paper-line']} style:width="{width}px"></span>
      {/each}
    </span>
    <span class="min-w-0">
      <span class="block font-semibold [overflow-wrap:anywhere]">{paper.name.replace(/\.pdf$/i, '')}</span>
      <span class="block text-13 text-muted">{t.conversing.pdf(paper.pages)}</span>
      <a class="mt-2.5 inline-flex h-11 items-center rounded-full px-4 font-medium surface" href="/files/{paper.id}" download={paper.name}
        >{t.conversing.open}</a
      >
    </span>
  </div>
{/each}
{#each videos as video (video.id)}
  <!-- Nothing of it is loaded before it is touched. -->
  <!-- svelte-ignore a11y_media_has_caption (it is a video of the person, who has no captions to give) -->
  <video class="max-h-90 w-full max-w-[500px] rounded-[14px] bg-field" controls playsinline preload="none" aria-label={t.conversing.video(video.name)} src="/files/{video.id}"></video>
{/each}
{#each files.filter((one) => isSound(one.name)) as sound (sound.id)}
  <Sound file={sound} />
{/each}
{#each unshown as photo (photo.id)}
  <p class="text-13 text-muted">
    <a class="font-medium text-blue-ink" href="/files/{photo.id}" download={photo.name}>{photo.name}</a>
    {t.conversing.heic}
  </p>
{/each}
{#if photos.length > 0}
  <ul class="flex w-full max-w-[500px] gap-1.5">
    {#each photos as photo, index (photo.id)}
      {const tile = $derived(TILES[index % TILES.length]!)}
      <li class="min-w-0 flex-1">
        <a class={['flex h-23 items-center justify-center overflow-hidden rounded-[14px]', tile.ground]} href="/files/{photo.id}" target="_blank" rel="noopener">
          {#if broken.includes(photo.id)}
            <Icon name="image" color={tile.color} size={24} />
            <span class="sr-only">{photo.name}</span>
          {:else}
            <img class="size-full object-cover" src="/files/{photo.id}" alt={photo.name} loading="lazy" onerror={() => broken.push(photo.id)} />
          {/if}
        </a>
      </li>
    {/each}
  </ul>
{/if}
<DownloadAll count={files.length} href={all} />
