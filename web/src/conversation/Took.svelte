<script lang="ts">
  import { duration } from '../lib/format'
  import { t } from '../lib/page-texts'
  import type { AnswerTimes } from '../lib/protocol'

  type Props = { spent: AnswerTimes }
  let { spent }: Props = $props()

  const PARTS = ['waited', 'opened', 'thought', 'tools', 'wrote'] as const
  const all = $derived(PARTS.reduce((sum, part) => sum + spent[part], 0))
  const parts = $derived(PARTS.filter((part) => spent[part] > 0).map((part) => t.took[part](duration(spent[part]))))
</script>

<p class="pt-1 text-13 text-muted tabular-nums">{t.took.all(duration(all), parts.join(', '))}</p>
