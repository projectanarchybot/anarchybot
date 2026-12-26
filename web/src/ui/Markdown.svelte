<script module lang="ts">
  import { later, lazy } from '../lib/lazy'

  // Only for a table on a narrow screen.
  const tableCards = later(() => import('./TableCards.svelte'))
  // Only where an answer has a table, a drawing or a formula.
  const tableActions = lazy(() => import('./TableActions.svelte'))
  const diagram = lazy(() => import('./Diagram.svelte'))
  const formula = lazy(() => import('./Formula.svelte'))
  /** The languages of a block that is drawn. */
  const DRAWN = new Set(['mermaid', 'diagram'])
</script>

<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { Piece } from '../lib/conversation.svelte'
  import { decodeEntities, safeHref } from '../lib/markdown'
  import type { Block } from '../lib/markdown-blocks'
  import type { Inline } from '../lib/markdown-inline'
  import { narrow } from '../lib/app.svelte'
  import { outside } from '../lib/outside.svelte'
  import { newest } from '../lib/pace'

  type Props = {
    blocks: Block[]
    /** Shows where the text is being written, in this colour. */
    caret?: string
    /** The newest pieces of what is being written, which come into sight softly. */
    fresh?: Piece[]
    /** Draws a `[[Title]]`, in a text that was read for them. */
    wiki?: Snippet<[string]>
    /** On a narrow screen each line of a table becomes a card. */
    cards?: boolean
  }
  let { blocks, caret, fresh = [], wiki, cards = false }: Props = $props()

  const lastBlock = $derived(blocks.findLastIndex((block) => block.type !== 'space'))
</script>

<!--
  Every piece becomes an element here, one by one. What an agent writes never turns into HTML:
  a tag in the answer is shown as text, and an image becomes a link instead of a request to a stranger,
  unless the person chose to have pictures from outside loaded.
-->

<!-- `end`: these are the last words written so far, where the new pieces are. -->
{#snippet words(text: string, end: boolean)}
  {#if end && fresh.length > 0}
    {const cut = $derived(newest(text, fresh))}
    {cut.head}{#each cut.pieces as piece (piece.id)}<span class="fresh">{piece.text}</span>{/each}
  {:else}{text}{/if}
{/snippet}

{#snippet inline(tokens: Inline[], end: boolean)}
  {#each tokens as token, index (index)}
    {const last = $derived(end && index === tokens.length - 1)}
    {#if token.type === 'text'}
      {@render words(decodeEntities(token.text), last)}
    {:else if token.type === 'strong'}
      <strong>{@render inline(token.tokens, last)}</strong>
    {:else if token.type === 'em'}
      <em>{@render inline(token.tokens, last)}</em>
    {:else if token.type === 'del'}
      <del>{@render inline(token.tokens, last)}</del>
    {:else if token.type === 'codespan'}
      <code>{token.text}</code>
    {:else if token.type === 'formula'}
      {#await formula()}<code>{token.text}</code>{:then { default: Formula }}<Formula text={token.text} />{/await}
    {:else if token.type === 'wiki' && wiki}
      {@render wiki(token.title)}
    {:else if token.type === 'br'}
      <br />
    {:else if token.type === 'link'}
      {const href = $derived(safeHref(token.href))}
      {#if href}
        <a {href} target="_blank" rel="noopener noreferrer">{@render inline(token.tokens, last)}</a>
      {:else}
        {@render inline(token.tokens, last)}
      {/if}
    {:else if token.type === 'image'}
      {const href = $derived(safeHref(token.href))}
      {#if href && outside.loads && href.startsWith('https:')}
        <img class="max-w-full rounded-xl" src={href} alt={token.text} loading="lazy" referrerpolicy="no-referrer" />
      {:else if href}
        <a {href} target="_blank" rel="noopener noreferrer">{token.text || token.href}</a>
      {:else}
        {token.text}
      {/if}
    {:else if token.type === 'escape'}
      {token.text}
    {/if}
  {/each}
{/snippet}

{#snippet caretMark()}<span class="caret" aria-hidden="true"></span>{/snippet}

{#snippet pre(text: string)}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex (reachable by keyboard so it can be scrolled) -->
  <pre tabindex="0"><code>{text}</code></pre>
{/snippet}

{#snippet block(token: Block, withCaret: boolean)}
  {#if token.type === 'paragraph'}
    <p>{@render inline(token.tokens, withCaret)}{#if withCaret}{@render caretMark()}{/if}</p>
  {:else if token.type === 'text'}
    {@render inline(token.tokens, withCaret)}{#if withCaret}{@render caretMark()}{/if}
  {:else if token.type === 'heading'}
    <!-- The page already has its titles, so the answer starts below them. -->
    <svelte:element this={`h${Math.min(6, token.depth + 2)}`}>
      {@render inline(token.tokens, withCaret)}{#if withCaret}{@render caretMark()}{/if}
    </svelte:element>
  {:else if token.type === 'code' && token.lang && DRAWN.has(token.lang) && !token.open}
    {#await diagram()}{@render pre(token.text)}{:then { default: Diagram }}<Diagram text={token.text} />{/await}
  {:else if token.type === 'code'}
    {@render pre(token.text)}
  {:else if token.type === 'formula' && !token.open}
    {#await formula()}{@render pre(token.text)}{:then { default: Formula }}<Formula text={token.text} block />{/await}
  {:else if token.type === 'formula'}
    {@render pre(token.text)}
  {:else if token.type === 'list'}
    <svelte:element this={token.start === undefined ? 'ul' : 'ol'} start={token.start === 1 ? undefined : token.start}>
      {#each token.items as item, index (index)}
        <li>
          {#if item.task}<input type="checkbox" checked={item.checked} disabled aria-label={item.text} />{/if}
          {#each item.tokens as child, position (position)}
            {@render block(child, withCaret && index === token.items.length - 1 && position === item.tokens.length - 1)}
          {/each}
        </li>
      {/each}
    </svelte:element>
  {:else if token.type === 'blockquote'}
    <blockquote>
      {#each token.tokens as child, index (index)}{@render block(child, false)}{/each}
    </blockquote>
  {:else if token.type === 'table' && cards && narrow.current && token.header.length > 1 && token.rows.length > 0}
    {#await tableCards() then { default: TableCards }}<TableCards header={token.header} rows={token.rows} {inline} />{/await}
  {:else if token.type === 'table'}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex (reachable by keyboard so it can be scrolled) -->
    <div class="table" tabindex="0">
      <table>
        <thead>
          <tr>
            {#each token.header as cell, index (index)}
              <th style:text-align={cell.align}>{@render inline(cell.tokens, false)}</th>
            {/each}
          </tr>
        </thead>
        <tbody>
          {#each token.rows as row, index (index)}
            <tr>
              {#each row as cell, position (position)}
                <td style:text-align={cell.align}>{@render inline(cell.tokens, false)}</td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    <!-- Not while it is still being written. -->
    {#if cards && caret === undefined}
      <div class="flex flex-wrap gap-2">
        {#await tableActions() then { default: TableActions }}<TableActions header={token.header} rows={token.rows} />{/await}
      </div>
    {/if}
  {:else if token.type === 'hr'}
    <hr />
  {/if}
{/snippet}

<div class="markdown" style:--caret={caret}>
  {#each blocks as token, index (index)}
    {@render block(token, caret !== undefined && index === lastBlock)}
  {/each}
</div>

<style>
  .markdown {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 0;
    font-size: calc(15px * var(--letters, 1));
    line-height: 23px;
    overflow-wrap: anywhere;
  }

  h3,
  h4,
  h5,
  h6 {
    font-size: calc(16px * var(--letters, 1));
    font-weight: 600;
  }

  strong {
    font-weight: 600;
  }

  em {
    font-style: italic;
  }

  a {
    color: var(--blue-ink);
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  code {
    padding: 2px 5px;
    border-radius: 6px;
    background: var(--field);
    font-family: var(--font-mono);
    font-size: calc(13px * var(--letters, 1));
  }

  pre {
    overflow-x: auto;
    padding: 12px 16px;
    border-radius: 12px;
    background: var(--field);
    line-height: 20px;
  }

  pre code {
    padding: 0;
    background: none;
    overflow-wrap: normal;
  }

  ul,
  ol {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding-left: 22px;
  }

  ul {
    list-style: disc;
  }

  ol {
    list-style: decimal;
  }

  li::marker {
    color: var(--muted);
  }

  blockquote {
    padding-left: 14px;
    border-left: 2px solid var(--line);
    color: var(--muted);
  }

  .table {
    overflow-x: auto;
    border: 1px solid var(--line);
    border-radius: 12px;
  }

  table {
    min-width: 100%;
    font-size: calc(14px * var(--letters, 1));
    line-height: 20px;
  }

  th,
  td {
    padding: 8px 14px;
    text-align: left;
    vertical-align: top;
  }

  th {
    font-weight: 500;
    color: var(--muted);
  }

  td {
    border-top: 1px solid var(--line);
  }

  hr {
    border-color: var(--line);
  }

  .caret {
    display: inline-block;
    width: 4px;
    height: 17px;
    margin-left: 4px;
    border-radius: 2px;
    vertical-align: -0.18em;
    background: var(--caret);
  }

  @media (prefers-reduced-motion: no-preference) {
    .fresh {
      animation: come 250ms ease-out;
    }
  }

  @keyframes come {
    from {
      opacity: 0;
    }
  }
</style>
