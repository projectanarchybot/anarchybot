<script lang="ts">
  import type { HTMLTextareaAttributes } from 'svelte/elements'
  import { t } from '../lib/page-texts'

  type Props = Pick<HTMLTextareaAttributes, 'placeholder' | 'onchange'> & { label: string; value: string }
  let { label, value = $bindable(), ...rest }: Props = $props()

  const helpId = $props.id()
</script>

<!-- The only sites of something a bot does, one to a line. -->
<label class="flex flex-col gap-2 font-medium">
  {label}
  <textarea class="control min-h-18 resize-y py-3 font-normal max-mid:text-16" autocomplete="off" spellcheck="false" aria-describedby={helpId} bind:value {...rest}></textarea>
</label>
<p class="text-13 text-muted" id={helpId}>{t.trust.sitesHelp}</p>
