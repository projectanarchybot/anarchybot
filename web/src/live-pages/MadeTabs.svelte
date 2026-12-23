<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import { agentHref, madeHref } from '../lib/route'
  import Segmented from '../ui/Segmented.svelte'

  type Props = { agentId: string; shown: 'profile' | 'made' }
  let { agentId, shown }: Props = $props()

  const app = useApp()
  const asked = latest(() => {
    void app.workspace?.pagesRev
    return () => app.ask({ type: 'madeBy', agentId })
  })
</script>

<!-- Only a bot that already made something has a second side. -->
{#if shown === 'made' || asked.value?.length}
  <div class="flex flex-none justify-center pb-3">
    <Segmented
      label={t.livePages.tabs.label}
      options={[
        { value: 'profile', label: t.livePages.tabs.profile },
        { value: 'made', label: t.livePages.tabs.made },
      ]}
      bind:value={() => shown, (chosen) => (location.hash = chosen === 'made' ? madeHref(agentId) : agentHref(agentId))}
    />
  </div>
{/if}
