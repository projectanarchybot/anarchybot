<script lang="ts">
  import type { Recap } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'

  type Props = { recap: Recap }
  let { recap }: Props = $props()

  const DAY_MS = 24 * 60 * 60 * 1000
  const days = $derived(Math.floor((Date.now() - recap.at) / DAY_MS))
  const id = $props.id()
</script>

<section class="flex flex-col gap-1.5 rounded-[18px] bg-field p-4" aria-labelledby={id}>
  <h2 {id} class="flex items-center gap-2 text-13 font-semibold text-muted">
    <Icon name={more.history} size={16} />{t.long.recap(days)}
  </h2>
  <p class="text-15 [overflow-wrap:anywhere]">{recap.text}</p>
</section>
