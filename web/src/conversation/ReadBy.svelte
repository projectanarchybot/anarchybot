<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { list } from '../lib/format'
  import { t } from '../lib/page-texts'

  /** Who read the message the person asked about. */
  let { people }: { people: string[] } = $props()

  const app = useApp()
  const names = $derived(people.map((id) => app.otherPerson(id) ?? t.you))
</script>

<p class="text-13 text-muted" role="status">{names.length > 0 ? t.inGroup.readBy(list(names), names.length > 1) : t.inGroup.noReader}</p>
