<script lang="ts">
  import type { ReadyService } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import BrandMark from '../ui/BrandMark.svelte'
  import { markOf } from '../ui/brands'
  import Icon from '../ui/Icon.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import Spinner from '../ui/Spinner.svelte'

  type Props = {
    /** Absent until the server says which there are. */
    ready: ReadyService[] | undefined
    /** The one the person came back from, where the focus returns: its key, or `''` for another. */
    last: string | undefined
    onpick: (service?: ReadyService) => void
  }
  let { ready, last, onpick }: Props = $props()

  const words = $derived(t.connectors.keyed)
</script>

{#snippet row(id: string, title: string, about: string, pick: () => void)}
  <li>
    <button type="button" class="flex min-h-15 w-full items-center gap-3 rounded-[18px] bg-field px-3.5 text-left" onclick={pick} {@attach (node) => (last === id ? node.focus() : undefined)}>
      {#if id}
        <BrandMark src={markOf(id)} other={{ icon: 'globe', tone: 'blue' }} />
      {:else}
        <IconTile icon="plus" tone="field" />
      {/if}
      <span class="flex min-w-0 flex-1 flex-col">
        <span class="font-semibold">{title}</span>
        <span class="text-13 text-muted">{about}</span>
      </span>
      <Icon name={more.chevronRight} class="text-muted" />
    </button>
  </li>
{/snippet}

<p class="flex items-start gap-2 text-13 text-muted">
  <Icon name="shield" class="text-green-ink" />
  <span class="min-w-0 flex-1">{words.onlyLooks}</span>
</p>
<ul class="flex flex-col gap-2">
  {#each ready ?? [] as service (service.key)}
    {@render row(service.key, service.name, words.ready[service.key]?.about ?? service.address, () => onpick(service))}
  {:else}
    {#if !ready}<li class="flex justify-center text-muted"><Spinner label={words.loading} /></li>{/if}
  {/each}
  {@render row('', words.other, words.otherNote, () => onpick())}
</ul>
