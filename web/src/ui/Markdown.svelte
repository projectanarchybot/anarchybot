<script lang="ts">
  import type { Token, Tokens } from 'marked'
  import type { Snippet } from 'svelte'
  import type { Piece } from '../lib/conversation.svelte'
  import { decodeEntities, safeHref } from '../lib/markdown'
  import { newest } from '../lib/pace'

  type Props = {
    blocks: Token[]
    /** Shows where the text is being written, in this colour. */
    caret?: string
    /** The newest pieces of what is being written, which come into sight softly. */
    fresh?: Piece[]
    /** Draws a `[[Title]]`, in a text that was read for them. */
    wiki?: Snippet<[string]>
  }
  let { blocks, caret, fresh = [], wiki }: Props = $props()

  const lastBlock = $derived(blocks.findLastIndex((block) => block.type !== 'space'))
</script>

<!--
  Every piece becomes an element here, one by one. What an agent writes never turns into HTML:
  a tag in the answer is shown as text, and an image becomes a link instead of a request to a stranger.
-->

<!-- `end`: these are the last words written so far, where the new pieces are. -->
{#snippet words(text: string, end: boolean)}
  {#if end && fresh.length > 0}
    {const cut = $derived(newest(text, fresh))}
    {cut.head}{#each cut.pieces as piece (piece.id)}<span class="fresh">{piece.text}</span>{/each}
  {:else}{text}{/if}
{/snippet}

{#snippet inline(tokens: Token[], end: boolean)}
  {#each tokens as token, index (index)}
    {const last = $derived(end && index === tokens.length - 1)}
    {#if token.type === 'text'}
      {#if 'tokens' in token && token.tokens}{@render inline(token.tokens, last)}{:else}{@render words(decodeEntities((token as Tokens.Text).text), last)}{/if}
    {:else if token.type === 'strong'}
      <strong>{@render inline((token as Tokens.Strong).tokens, last)}</strong>
    {:else if token.type === 'em'}
      <em>{@render inline((token as Tokens.Em).tokens, last)}</em>
    {:else if token.type === 'del'}
      <del>{@render inline((token as Tokens.Del).tokens, last)}</del>
    {:else if token.type === 'codespan'}
      <code>{(token as Tokens.Codespan).text}</code>
    {:else if token.type === 'wiki' && wiki}
      {@render wiki((token as Tokens.Generic).title as string)}
    {:else if token.type === 'br'}
      <br />
    {:else if token.type === 'link'}
      {const link = $derived(token as Tokens.Link)}
      {const href = $derived(safeHref(link.href))}
      {#if href}
        <a {href} target="_blank" rel="noopener noreferrer">{@render inline(link.tokens, last)}</a>
      {:else}
        {@render inline(link.tokens, last)}
      {/if}
    {:else if token.type === 'image'}
      {const image = $derived(token as Tokens.Image)}
      {const href = $derived(safeHref(image.href))}
      {#if href}
        <a {href} target="_blank" rel="noopener noreferrer">{image.text || image.href}</a>
      {:else}
        {image.text}
      {/if}
    {:else if token.type === 'escape'}
      {(token as Tokens.Escape).text}
    {:else}
      {token.raw}
    {/if}
  {/each}
{/snippet}

{#snippet caretMark()}<span class="caret" aria-hidden="true"></span>{/snippet}

{#snippet block(token: Token, withCaret: boolean)}
  {#if token.type === 'paragraph'}
    <p>{@render inline((token as Tokens.Paragraph).tokens, withCaret)}{#if withCaret}{@render caretMark()}{/if}</p>
  {:else if token.type === 'text'}
    {const text = $derived(token as Tokens.Text)}
    {#if text.tokens}{@render inline(text.tokens, withCaret)}{:else}{@render words(decodeEntities(text.text), withCaret)}{/if}{#if withCaret}{@render caretMark()}{/if}
  {:else if token.type === 'heading'}
    {const heading = $derived(token as Tokens.Heading)}
    <!-- The page already has its titles, so the answer starts below them. -->
    <svelte:element this={`h${Math.min(6, heading.depth + 2)}`}>
      {@render inline(heading.tokens, withCaret)}{#if withCaret}{@render caretMark()}{/if}
    </svelte:element>
  {:else if token.type === 'code'}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex (reachable by keyboard so it can be scrolled) -->
    <pre tabindex="0"><code>{(token as Tokens.Code).text}</code></pre>
  {:else if token.type === 'list'}
    {const list = $derived(token as Tokens.List)}
    <svelte:element this={list.ordered ? 'ol' : 'ul'} start={typeof list.start === 'number' && list.start !== 1 ? list.start : undefined}>
      {#each list.items as item, index (index)}
        <li>
          {#if item.task}<input type="checkbox" checked={item.checked} disabled aria-label={item.text} />{/if}
          {#each item.tokens as child, position (position)}
            {@render block(child, withCaret && index === list.items.length - 1 && position === item.tokens.length - 1)}
          {/each}
        </li>
      {/each}
    </svelte:element>
  {:else if token.type === 'blockquote'}
    <blockquote>
      {#each (token as Tokens.Blockquote).tokens as child, index (index)}{@render block(child, false)}{/each}
    </blockquote>
  {:else if token.type === 'table'}
    {const table = $derived(token as Tokens.Table)}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex (reachable by keyboard so it can be scrolled) -->
    <div class="table" tabindex="0">
      <table>
        <thead>
          <tr>
            {#each table.header as cell, index (index)}
              <th style:text-align={cell.align}>{@render inline(cell.tokens, false)}</th>
            {/each}
          </tr>
        </thead>
        <tbody>
          {#each table.rows as row, index (index)}
            <tr>
              {#each row as cell, position (position)}
                <td style:text-align={cell.align}>{@render inline(cell.tokens, false)}</td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {:else if token.type === 'hr'}
    <hr />
  {:else if token.type !== 'space' && token.type !== 'def' && token.type !== 'checkbox'}
    <p>{token.raw}</p>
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
