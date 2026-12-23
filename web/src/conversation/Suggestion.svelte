<script lang="ts">
  import { t } from '../lib/page-texts'
  import Icon from '../ui/Icon.svelte'

  /** The next thing to ask that the answer suggests. A press writes it, and sends nothing. */
  let { text, onuse }: { text: string; onuse: (text: string) => void } = $props()
</script>

<button
  type="button"
  class="flex min-h-11 max-w-full items-center gap-2 self-start rounded-[22px] border border-line px-4 text-left font-medium hover:bg-field"
  aria-label={t.conversing.suggestion(text)}
  onclick={() => onuse(text)}
>
  <Icon name="sparkle" size={16} class="text-muted" />
  <span class="min-w-0 truncate">{text}</span>
</button>
