<script lang="ts">
  import { t } from '../lib/texts'

  type Props = { added: number; removed: number; class?: string }
  let { added, removed, class: extra }: Props = $props()
</script>

<span class={['flex tabular-nums', extra]}>
  <span class="sr-only">{t.addedRemoved(added, removed)}</span>
  <span class="text-green-ink" aria-hidden="true">+{added}</span>
  <span class="text-red-ink" aria-hidden="true">−{removed}</span>
</span>
