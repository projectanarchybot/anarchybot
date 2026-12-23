<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { FlowDraft } from './draft.svelte'

  type Props = { draft: FlowDraft; onsave: () => void }
  let { draft, onsave }: Props = $props()

  const app = useApp()
</script>

<input
  onkeydown={(event) => event.key === 'Enter' && onsave()}
  class="h-11 w-60 min-w-0 flex-1 rounded-xl bg-transparent px-1 text-18 font-semibold placeholder:text-muted mid:flex-none"
  aria-label={t.flows.name}
  placeholder={t.flows.name}
  autocomplete="off"
  maxlength="40"
  readonly={draft.proposed || !app.participates}
  bind:value={draft.name}
/>
