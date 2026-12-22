<script lang="ts">
  import { narrow } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import { FLOWS, ROUTINES } from '../lib/route'
  import Segmented from '../ui/Segmented.svelte'

  type Props = { page: 'routines' | 'flows' }
  let { page }: Props = $props()
</script>

<!-- Routines and flows are one place with two views, each with its address. -->
<Segmented
  label={t.flows.views}
  options={[
    { value: 'routines', label: t.routines },
    { value: 'flows', label: t.flows.title },
  ]}
  fill={narrow.current}
  bind:value={() => page, (next) => (location.hash = next === 'flows' ? FLOWS : ROUTINES)}
/>
