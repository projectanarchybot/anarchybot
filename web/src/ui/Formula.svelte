<!-- A formula, drawn by the browser from the MathML built here one element at a time: nothing of the text becomes HTML. -->
<script lang="ts">
  import type { Attachment } from 'svelte/attachments'
  import { readFormula, type Formula as Tree } from '../lib/formula'

  /** `block`: on a line of its own, larger and centred. */
  let { text, block = false }: { text: string; block?: boolean } = $props()

  const MATH = 'http://www.w3.org/1998/Math/MathML'
  const read = $derived(readFormula(text))

  function element(node: Tree): Element {
    const made = document.createElementNS(MATH, node.tag)
    if (node.tag === 'mspace') made.setAttribute('width', node.width)
    else if ('text' in node) {
      made.textContent = node.text
      // A name of one letter is slanted by itself, and a longer one must not be.
      if (node.upright && node.text.length === 1) made.setAttribute('mathvariant', 'normal')
    } else made.append(...node.children.map(element))
    return made
  }

  const drawn = $derived.by((): Attachment<HTMLElement> => {
    const formula = read
    return (host) => {
      if (!formula) return
      const math = document.createElementNS(MATH, 'math')
      if (block) math.setAttribute('display', 'block')
      math.append(element(formula))
      host.replaceChildren(math)
    }
  })
</script>

{#if !read}
  <code>{text}</code>
{:else}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex (a long one is scrolled by keyboard) -->
  <span class={block ? 'block max-w-full overflow-x-auto py-1' : 'inline'} tabindex={block ? 0 : undefined} {@attach drawn}></span>
{/if}
