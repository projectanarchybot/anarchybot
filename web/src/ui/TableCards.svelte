<script lang="ts">
  import type { Snippet } from 'svelte'
  import { decodeEntities } from '../lib/markdown'
  import type { Cell } from '../lib/markdown-blocks'
  import type { Inline } from '../lib/markdown-inline'
  import { t } from '../lib/page-texts'
  import Button from './Button.svelte'
  import Icon from './Icon.svelte'
  import IconButton from './IconButton.svelte'
  import Modal from './Modal.svelte'
  import { more } from './moreIcons'

  type Props = { header: Cell[]; rows: Cell[][]; inline: Snippet<[Inline[], boolean]> }
  let { header, rows, inline }: Props = $props()

  const titleId = $props.id()
  let whole = $state(false)
  let copied = $state(false)

  const textOf = (tokens: Inline[]): string =>
    tokens.map((token) => ('tokens' in token ? textOf(token.tokens) : 'text' in token ? decodeEntities(token.text) : '')).join('')

  /** Cells apart by tabs, which a sheet of numbers takes as they are. */
  async function copy() {
    const lines = [header, ...rows].map((row) => row.map((cell) => textOf(cell.tokens)).join('\t'))
    // A browser that refuses leaves the table on screen, to be selected.
    await navigator.clipboard.writeText(lines.join('\n')).then(
      () => (copied = true),
      () => {},
    )
  }
</script>

<div class="flex flex-col gap-3">
  {#each rows as row, index (index)}
    <section class="flex flex-col gap-0.5 rounded-[18px] border border-line p-3.5">
      <h3 class="font-semibold">{@render inline(row[0]?.tokens ?? [], false)}</h3>
      <dl>
        {#each header.slice(1) as name, column (column)}
          <div class="flex min-h-[26px] items-center gap-3">
            <dt class="min-w-0 flex-1 text-13 text-muted">{@render inline(name.tokens, false)}</dt>
            <dd class="min-w-0 text-right font-medium tabular-nums [overflow-wrap:anywhere]">{@render inline(row[column + 1]?.tokens ?? [], false)}</dd>
          </div>
        {/each}
      </dl>
    </section>
  {/each}
  <div class="flex gap-2">
    <Button class="flex h-11 items-center gap-2 px-4" onclick={copy}>
      <Icon name={more.copy} size={16} />
      <span role="status">{copied ? t.conversing.copied : t.conversing.copy}</span>
    </Button>
    <Button class="flex h-11 items-center gap-2 px-4" onclick={() => (whole = true)}>
      <Icon name={more.maximize} size={16} />
      {t.conversing.whole}
    </Button>
  </div>
</div>

{#if whole}
  <Modal labelledby={titleId} width={900} onclose={() => (whole = false)}>
    <header class="flex flex-none items-center gap-3 px-6 pt-5.5 pb-3 max-mid:px-5 max-mid:pt-4">
      <h2 class="min-w-0 flex-1 text-20 font-semibold" id={titleId}>{t.conversing.table}</h2>
      <IconButton icon="x" label={t.close} look="outline" size={44} onclick={() => (whole = false)} />
    </header>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex (reachable by keyboard so it can be scrolled) -->
    <div class="markdown min-h-0 overflow-auto px-5 pb-5" tabindex="0">
      <table class="min-w-full text-13">
        <thead>
          <tr>{#each header as cell, column (column)}<th class="px-3 py-2 text-left font-medium text-muted">{@render inline(cell.tokens, false)}</th>{/each}</tr>
        </thead>
        <tbody>
          {#each rows as row, index (index)}
            <tr class="border-t border-line">
              {#each row as cell, column (column)}<td class="px-3 py-2 align-top">{@render inline(cell.tokens, false)}</td>{/each}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </Modal>
{/if}
