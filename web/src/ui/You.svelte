<script lang="ts">
  import { t } from '../lib/texts'

  /** The person, drawn where a bot would be. */
  type Props = { size: number; waiting?: boolean; class?: string }
  let { size, waiting = false, class: extra = 'text-13' }: Props = $props()
</script>

<span
  class={['flex flex-none items-center justify-center rounded-full border-2 bg-panel font-semibold', waiting ? 'border-orange' : 'border-outline', extra]}
  style:width="{size}px"
  style:height="{size}px"
>
  {t.you}
</span>
