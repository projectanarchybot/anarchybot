<script lang="ts">
  import { narrow } from '../lib/app.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import type { Group } from './details'

  /** A named group of lines. One that leads nowhere only tells how it stands. */
  let { title, lines }: Group = $props()
</script>

<section>
  <h3 class="px-3.5 pt-2 pb-1 text-13 font-medium text-muted">{title}</h3>
  <ul class="overflow-hidden rounded-[22px] bg-field mid:rounded-[18px] mid:py-1">
    {#each lines as line, index (line.name)}
      <li>
        <svelte:element
          this={line.href ? 'a' : line.onclick ? 'button' : 'div'}
          type={line.onclick && !line.href ? 'button' : undefined}
          class="flex h-13.5 w-full items-center gap-3 px-3.5 text-left mid:h-11 mid:px-3"
          href={line.href}
          onclick={line.onclick}
          role={line.href || line.onclick ? undefined : 'group'}
        >
          <IconTile icon={line.icon} tone={line.tone} size={narrow.current ? 28 : 24} />
          <span class="min-w-0 flex-1 truncate text-16 font-medium mid:text-14">{line.name}</span>
          {#if line.value}<span class="max-w-1/2 truncate text-14 text-muted tabular-nums first-letter:uppercase">{line.value}</span>{/if}
          {#if line.href || line.onclick}<Icon name={more.chevronRight} size={16} class="text-muted" />{/if}
        </svelte:element>
        {#if narrow.current && index < lines.length - 1}<span class="ml-13.5 block h-px bg-line"></span>{/if}
      </li>
    {/each}
  </ul>
</section>
