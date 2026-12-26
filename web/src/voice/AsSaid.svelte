<script lang="ts">
  import { t } from '../lib/page-texts'

  /** Says that a dictation was cleaned, while it is still in the field, and puts back what was said. */
  type Props = { text: string; raw: string; value: string; onvalue: (value: string) => void; onused: () => void }
  let { text, raw, value, onvalue, onused }: Props = $props()

  // A field of a list takes the words without the stop of their end.
  const bare = (words: string) => words.replace(/[.!?…]+$/, '')
  const at = $derived(value.lastIndexOf(bare(text)))

  function restore() {
    onvalue(value.slice(0, at) + bare(raw) + value.slice(at + bare(text).length))
    onused()
  }
</script>

{#if at >= 0}
  <p class="text-center text-13 text-muted" role="status">
    {t.voice.cleaned}
    <button type="button" class="min-h-11 px-2 font-medium text-blue-ink underline" onclick={restore}>{t.voice.asSaid}</button>
  </p>
{/if}
