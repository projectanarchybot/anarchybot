<script lang="ts">
  import { t } from '../lib/page-texts'
  import type { Block, LivePage } from '../lib/protocol'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'
  import Alerted from './Alerted.svelte'
  import Chart from './Chart.svelte'
  import Dates from './Dates.svelte'
  import Parts from './Parts.svelte'
  import { noteInk, withUnit } from './values'

  type Props = {
    blocks: Block[]
    /** Within a conversation: tighter, with smaller bars. */
    small?: boolean
    /** Asks for another of one block. Absent where only looking is possible. */
    onchange?: (block: Block) => void
    /** The numbers of the panel of a team, drawn larger. */
    big?: boolean
    /** The page they are of, where a warning can be acted on. */
    page?: LivePage
    /** Where the calendar is, for dates that offer to open it. */
    agenda?: string
    /** A line of a checklist was touched. Absent, the marks only show how things are. */
    ontick?: (block: Block, item: number, done: boolean) => void
  }
  let { blocks, small = false, big = false, page, agenda, onchange, ontick }: Props = $props()

  /** The charts whose numbers are shown as a table. */
  let tables = $state<Record<number, boolean>>({})
</script>

{#snippet change(block: Block, place = '')}
  {#if onchange}
    <Button
      look="quiet"
      class={['change flex h-10 items-center gap-2 px-3.5 text-13 max-mid:h-11', place]}
      aria-label="{t.livePages.changeHere}: {('title' in block.body && block.body.title) || block.id}"
      onclick={() => onchange(block)}
    >
      <Icon name="messageCircle" size={16} />{t.livePages.changeHere}
    </Button>
  {/if}
{/snippet}

{#snippet head(block: Block, title: string | undefined, end?: 'table')}
  {#if title !== undefined || onchange || end}
    <div class="flex min-h-10 items-center gap-2">
      <h3 class={['min-w-0 flex-1 text-16 font-semibold', small && 'text-15']}>{title}</h3>
      {@render change(block)}
      {#if end}
        <IconButton
          icon={tables[block.id] ? 'chartColumn' : 'menu'}
          label={tables[block.id] ? t.livePages.asChart : t.livePages.asTable}
          look="field"
          iconSize={18}
          onclick={() => (tables[block.id] = !tables[block.id])}
        />
      {/if}
    </div>
  {/if}
{/snippet}

{#snippet table(label: string, columns: string[], rows: string[][])}
  <!-- Reached by the keys, to be scrolled when it does not fit. -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div class="overflow-x-auto" role="region" aria-label={label} tabindex="0">
    <table class="w-full border-collapse text-left">
      <thead>
        <tr>
          {#each columns as column, at (at)}
            <th class={['py-2 text-13 font-medium text-muted', at > 0 && 'w-28 pl-4 text-right']} scope="col">{column}</th>
          {/each}
        </tr>
      </thead>
      <tbody>
        {#each rows as row, line (line)}
          <tr class="border-t border-line">
            {#each row as cell, at (at)}
              <td class={['h-11 py-2', at === 0 ? 'font-medium' : 'pl-4 text-right']}>{cell}</td>
            {/each}
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
{/snippet}

<div class="flex flex-wrap gap-3.5">
  {#each blocks as block (block.id)}
    {const body = $derived(block.body)}
    {#if body.kind === 'numbers'}
      <!-- On a screen with room the button lies over the last card, so that it takes none. -->
      <div class="group relative flex w-full flex-col gap-1">
        <dl class="flex flex-wrap gap-3">
          {#each body.items as item, at (at)}
            <div class={['flex min-w-40 flex-1 flex-col border border-line bg-card', big ? 'gap-1.5 rounded-[24px] p-4.5' : 'rounded-[22px] p-4']}>
              <dt class={['text-13 text-muted', big && 'leading-4.5']}>{item.label}</dt>
              <dd class={['font-semibold', big ? 'text-34 leading-10' : 'text-28']}>{item.value}</dd>
              {#if item.note}
                <dd class={['text-13', noteInk(item.tone), big && 'leading-4.5']}>{item.note}</dd>
              {/if}
            </div>
          {/each}
        </dl>
        {@render change(block, 'self-end mid:absolute mid:top-1.5 mid:right-1.5')}
      </div>
    {:else if body.kind === 'alert'}
      {#if page}
        <Alerted {page} {body} />
      {:else}
        <section class="w-full rounded-[24px] bg-orange-soft p-4">
          <h3 class="font-semibold">{body.title}</h3>
          <p class="text-13">{body.text}</p>
        </section>
      {/if}
    {:else if body.kind === 'button'}
      <!-- A button is drawn by who shows the page, which knows what it does. -->
    {:else}
      <section
        class={[
          'group flex min-w-0 flex-col border border-line bg-card',
          // What comes and how far each got are the larger cards of a panel.
          body.kind === 'dates' ? 'gap-1 rounded-[24px] p-4.5' : body.kind === 'progress' ? 'gap-3 rounded-[24px] p-4.5' : ['gap-2 p-4', small ? 'rounded-[18px]' : 'rounded-[22px]'],
          body.kind === 'chart' ? 'flex-[999_1_340px]' : body.kind === 'checklist' ? 'flex-[1_0_320px] max-mid:flex-[1_1_100%]' : 'w-full',
        ]}
      >
        {#if body.kind === 'text'}
          {@render head(block, body.title)}
          <p class="break-words whitespace-pre-wrap">{body.text}</p>
        {:else if body.kind === 'table'}
          {@render head(block, body.title)}
          {@render table(body.title ?? t.livePages.table, body.columns, body.rows)}
        {:else if body.kind === 'chart'}
          {@render head(block, body.title, 'table')}
          {#if tables[block.id]}
            {@render table(body.title, [t.livePages.name, body.unit ?? t.livePages.value], body.points.map(([name, value]) => [name, withUnit(value, body.unit)]))}
          {:else}
            <div class="mt-auto"><Chart title={body.title} unit={body.unit} points={body.points} {small} /></div>
          {/if}
        {:else if body.kind === 'dates'}
          <Dates {body} {agenda} />
        {:else if body.kind === 'progress'}
          <Parts {body} />
        {:else if body.kind === 'checklist'}
          {@render head(block, body.title)}
          <ul class="flex flex-col">
            {#each body.items as item, at (at)}
              <li>
                <label class={['flex items-center gap-3', small ? 'min-h-11' : 'min-h-10 max-mid:min-h-11', ontick && 'cursor-pointer']}>
                  <input
                    type="checkbox"
                    class="mark"
                    checked={item.done}
                    disabled={!ontick}
                    onchange={(event) => ontick?.(block, at, event.currentTarget.checked)}
                  />
                  <span class={['min-w-0 flex-1 break-words', item.done && 'text-muted']}>{item.text}</span>
                </label>
              </li>
            {/each}
          </ul>
        {:else}
          {@render head(block, undefined)}
          {const source = $derived(body.data ?? (body.file && `/files/${body.file}`))}
          {#if source}
            <img class="max-h-105 max-w-full self-start rounded-[18px]" src={source} alt={body.alt} />
          {:else}
            <p class="text-muted"><Icon name={more.eye} size={16} /> {body.alt}</p>
          {/if}
        {/if}
      </section>
    {/if}
  {/each}
</div>

<style>
  .mark {
    position: relative;
    flex: none;
    appearance: none;
    width: 22px;
    height: 22px;
    border: 2px solid var(--outline);
    border-radius: 50%;
  }

  .mark:checked {
    border-color: var(--green);
    background: var(--green);
  }

  .mark:checked::after {
    position: absolute;
    top: 3px;
    left: 6px;
    width: 6px;
    height: 10px;
    border: solid #fff;
    border-width: 0 2px 2px 0;
    content: '';
    rotate: 45deg;
  }

  /* With a mouse it shows where the pointer or the keys are; a table always shows it, as drawn. */
  @media (hover: hover) and (width >= 820px) {
    .group :global(.change) {
      opacity: 0;
    }

    .group:hover :global(.change),
    .group:focus-within :global(.change),
    .group:has(table) :global(.change) {
      opacity: 1;
    }
  }

  @media print {
    .group :global(.change) {
      display: none;
    }
  }
</style>
