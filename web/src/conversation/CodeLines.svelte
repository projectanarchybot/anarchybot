<script lang="ts">
  import type { DiffLine } from '../lib/protocol'

  type Props = { lines: DiffLine[]; label: string }
  let { lines, label }: Props = $props()

  const SIGN = { same: ' ', added: '+', removed: '-' }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex (reachable by keyboard so it can be scrolled) -->
<div class="code" role="region" aria-label={label} tabindex="0">
  <div class="lines">
    {#each lines as line, index (index)}
      <div class="line {line.kind}">
        <span class="number">{line.number}</span><span class="sign">{SIGN[line.kind]}</span><code>{line.text}</code>
      </div>
    {/each}
  </div>
</div>

<style>
  .code {
    overflow-x: auto;
    padding-block: 10px;
    background: var(--field);
    font-family: var(--font-mono);
    font-size: 13px;
  }

  .code:focus-visible {
    outline-offset: -2px;
  }

  .lines {
    width: max-content;
    min-width: 100%;
  }

  .line {
    display: flex;
    align-items: center;
    height: 30px;
    padding-inline: 14px;
    white-space: pre;
  }

  .number {
    flex: none;
    width: 4ch;
    text-align: right;
    font-size: 12px;
    color: var(--muted);
  }

  .sign {
    flex: none;
    width: 34px;
    text-align: center;
  }

  .added {
    background: var(--green-soft);
    color: var(--green-ink);
  }

  .removed {
    background: var(--red-soft);
    color: var(--red-ink);
  }

  @media (width < 820px) {
    .code {
      font-size: 12px;
    }

    .line {
      height: 26px;
    }
  }
</style>
