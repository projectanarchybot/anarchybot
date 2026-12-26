<!-- A drawing of the flow, sequence or time line a block of text says. The text is one touch away, and stays when it cannot be read. -->
<script lang="ts">
  import { readDiagram } from '../lib/diagram'
  import { layOut } from '../lib/diagram-layout'
  import { t } from '../lib/page-texts'
  import Button from './Button.svelte'

  let { text }: { text: string } = $props()

  const id = $props.id()
  let asked = $state(false)

  const ink = document.createElement('canvas').getContext('2d')!
  ink.font = `14px ${getComputedStyle(document.body).fontFamily}`
  const drawing = $derived.by(() => {
    const diagram = readDiagram(text)
    return diagram && layOut(diagram, (words) => ink.measureText(words).width)
  })
</script>

{#snippet source()}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex (reachable by keyboard so it can be scrolled) -->
  <pre tabindex="0"><code>{text}</code></pre>
{/snippet}

{#if !drawing}
  {@render source()}
{:else}
  <figure class="flex flex-col items-start gap-1">
    {#if asked}
      <div class="w-full">{@render source()}</div>
    {:else}
      <!-- svelte-ignore a11y_no_noninteractive_tabindex (reachable by keyboard so it can be scrolled) -->
      <div class="diagram max-w-full overflow-x-auto rounded-xl border border-line" tabindex="0">
        <svg viewBox="0 0 {drawing.width} {drawing.height}" style:width="calc({drawing.width}px * var(--letters, 1))" role="group" aria-label={t.conversing.diagram}>
          <defs>
            <marker id="{id}-head" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="8" markerHeight="8" orient="auto">
              <path d="M0 0 L10 5 L0 10 z" class="head" />
            </marker>
          </defs>
          {#each drawing.strokes as stroke, at (at)}
            <path d={stroke.d} class={['stroke', stroke.dashed && 'dashed']} marker-end={stroke.head ? `url(#${id}-head)` : undefined} />
          {/each}
          {#each drawing.boxes as box, at (at)}
            {#if box.shape === 'choice'}
              <polygon
                class="box"
                points="{box.x + 14},{box.y} {box.x + box.width - 14},{box.y} {box.x + box.width},{box.y + box.height / 2} {box.x + box.width - 14},{box.y + box.height} {box.x + 14},{box.y + box.height} {box.x},{box.y + box.height / 2}"
              />
            {:else}
              <rect class="box" x={box.x} y={box.y} width={box.width} height={box.height} rx={box.shape === 'round' ? Math.min(box.height / 2, 18) : 8} />
            {/if}
          {/each}
          {#each drawing.words as word, at (at)}
            <text x={word.x} y={word.y} class={[word.over && 'over', word.strong && 'strong']} text-anchor={word.left ? 'start' : 'middle'} dominant-baseline="central">{word.text}</text>
          {/each}
        </svg>
      </div>
    {/if}
    <Button look="quiet" class="h-11 px-3 mid:h-9" onclick={() => (asked = !asked)}>{asked ? t.conversing.drawing : t.conversing.source}</Button>
  </figure>
{/if}

<style>
  svg {
    display: block;
    max-width: none;
    font-size: 14px;
  }

  .box {
    fill: var(--card);
    stroke: var(--outline);
    stroke-width: 1;
  }

  .stroke {
    fill: none;
    stroke: var(--muted);
    stroke-width: 1.5;
  }

  .dashed {
    stroke-dasharray: 5 4;
  }

  .head {
    fill: var(--muted);
  }

  text {
    fill: var(--ink);
  }

  .strong {
    font-weight: 600;
  }

  /* What is said over a line stays readable where it crosses it. */
  .over {
    fill: var(--muted);
    stroke: var(--card);
    stroke-width: 5;
    paint-order: stroke;
  }
</style>
