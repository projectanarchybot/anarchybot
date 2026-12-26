<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { now } from '../lib/clock.svelte'
  import { dayAndTime } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { Visiting } from '../lib/protocol'
  import Button from '../ui/Button.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import Tag from '../ui/Tag.svelte'
  import ItemRow from '../settings/ItemRow.svelte'
  import VisitDialog from './VisitDialog.svelte'

  /** Those who wrote at the site of the person, each in a talk of its own. */
  type Props = { agentId: string; name: string }
  let { agentId, name }: Props = $props()

  const app = useApp()
  const words = $derived(t.ties.site)
  /** A visitor writes without the screen being told, so the list is asked again. */
  const EVERY = 15_000

  let visitors = $state.raw<Visiting[]>([])
  let open = $state.raw<Visiting>()

  async function load() {
    if (document.hidden) return
    // What was shown stays until the next time it can be asked.
    visitors = await app.ask({ type: 'siteVisitors', agentId }).catch(() => visitors)
  }

  $effect(() => {
    void load()
    const again = setInterval(() => void load(), EVERY)
    return () => clearInterval(again)
  })

  const title = (one: Visiting) => words.visitor(dayAndTime(one.saidAt, now()))
</script>

{#if visitors.length > 0}
  <section class="card gap-2.5!">
    <h3 class="text-15 font-semibold">{words.visitors}</h3>
    <ul class="flex flex-col gap-2">
      {#each visitors as one (one.id)}
        <ItemRow title={title(one)} detail={one.wantsPerson ? words.wants : `“${one.last}”`} onopen={() => (open = one)}>
          {#snippet start()}<IconTile icon="globe" tone="blue" />{/snippet}
          {#snippet end()}
            {#if one.wantsPerson}
              <Button class="h-11 px-4" aria-label={`${words.reply}: ${title(one)}`} onclick={() => (open = one)}>{words.reply}</Button>
            {:else if one.answered}
              <Tag tone="green">{words.answered(name)}</Tag>
            {/if}
          {/snippet}
        </ItemRow>
      {/each}
    </ul>
  </section>
{/if}

{#if open}
  <VisitDialog
    {agentId}
    visit={open.id}
    title={title(open)}
    onclose={() => {
      open = undefined
      void load()
    }}
  />
{/if}
