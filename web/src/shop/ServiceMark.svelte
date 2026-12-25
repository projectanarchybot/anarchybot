<script lang="ts">
  import BrandMark from '../ui/BrandMark.svelte'
  import { markAt } from '../ui/brands'
  import { storeMarks } from './marks'
  import type { Service } from './services'

  /** The mark of a service of the store, or the drawing of a place on the network where it has none. */
  type Props = { service: Service; size?: number }
  let { service, size = 42 }: Props = $props()
</script>

<BrandMark src={storeMarks[service.key] ?? markAt(service.address)} other={{ icon: 'globe', tone: 'field' }} {size} lazy />
