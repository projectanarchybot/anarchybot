<script lang="ts">
  import type { Beside } from '../lib/protocol'
  import { conversationHref } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Aside from './Aside.svelte'

  type Props = { from: NonNullable<Beside['from']> }
  let { from }: Props = $props()
</script>

<Aside icon="messageCircle">
  {t.long.from}
  <a class="font-medium text-blue-ink underline underline-offset-3" href={conversationHref(from.id)}>{from.title}</a>
</Aside>
