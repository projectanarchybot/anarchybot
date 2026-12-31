<script lang="ts">
  import { untrack } from 'svelte'
  import { SvelteSet } from 'svelte/reactivity'
  import { Many } from '../conversation/many.svelte'
  import { together } from '../conversation/describe'
  import { iconOf, whatOf } from '../conversation/told'
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { Request } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import CheckRow from '../ui/CheckRow.svelte'
  import IconTile from '../ui/IconTile.svelte'

  /** Everything that waits, to answer several at once: what is risky stays out, and says so. */
  type Props = { requests: Request[] }
  let { requests }: Props = $props()

  const app = useApp()
  const many = new Many(app, () => requests)

  // Marked as the list appears. What arrives later was not seen: it starts unmarked.
  const marked = new SvelteSet(untrack(() => requests.filter((one) => together(one.approval)).map((one) => one.approval.id)))
  const chosen = $derived(requests.filter((one) => together(one.approval) && marked.has(one.approval.id) && !many.sent.has(one.approval.id)).map((one) => one.approval.id))
</script>

{#snippet tile(request: Request)}
  <IconTile icon={iconOf(request.approval)} tone={request.approval.kind === 'pay' ? 'green' : 'blue'} size={36} />
{/snippet}

<section class="flex flex-none flex-col gap-1 rounded-3xl surface p-5 max-mid:p-4" data-waits aria-label={t.requests.waiting(requests.length)}>
  <header class="flex items-center gap-3">
    <h2 class="min-w-0 flex-1 text-16 font-semibold">{t.requests.waiting(requests.length)}</h2>
    <span class="flex-none text-13 text-muted" role="status">{t.grouped.marked(chosen.length)}</span>
  </header>
  <ul class="flex flex-col">
    {#each requests as request (request.approval.id)}
      {const id = $derived(request.approval.id)}
      {const name = $derived(app.agent(request.agentId).name)}
      <li>
        {#if together(request.approval)}
          <CheckRow
            name={whatOf(request.approval)}
            detail={name}
            boxLast
            bind:checked={() => marked.has(id), (on) => (on ? marked.add(id) : marked.delete(id))}
          >
            {#snippet start()}{@render tile(request)}{/snippet}
          </CheckRow>
        {:else}
          <div class="flex min-h-13 items-center gap-3">
            {@render tile(request)}
            <span class="flex min-w-0 flex-1 flex-col">
              <span class="font-medium [overflow-wrap:anywhere]">{whatOf(request.approval)}</span>
              <span class="text-13 text-muted">{name}. {t.grouped.alone}</span>
            </span>
          </div>
        {/if}
      </li>
    {/each}
  </ul>
  {#if many.asking.failure}<Alert>{many.asking.failure}</Alert>{/if}
  <div class="flex flex-wrap items-center gap-1 pt-2">
    <Button look="strong" class="h-11 px-4.5" inert={many.still || chosen.length === 0} onclick={() => many.reply('once', chosen, true)}>
      {t.grouped.allow(chosen.length)}
    </Button>
    <Button look="quiet" class="h-11 px-4.5" data-safe inert={many.still || chosen.length === 0} onclick={() => many.reply('refuse', chosen)}>
      {t.grouped.refuse(chosen.length)}
    </Button>
  </div>
</section>
