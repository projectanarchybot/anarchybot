<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { Agent, Workspace } from '../lib/protocol'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import BotRow from './BotRow.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const hidden = $derived(workspace.agents.filter((one) => !one.removed && app.order.hidden?.includes(one.id)))
  const retired = $derived(workspace.agents.filter((one) => one.retired && !one.useOnly))

  const names = (bots: Agent[]) => new Intl.ListFormat(t.language).format(bots.map((one) => one.name))
</script>

{#snippet row(title: string, bots: Agent[], label: string, press: () => void)}
  <BotRow {title} detail={names(bots)}>
    {#snippet lead()}<Icon name={more.eye} size={18} class="text-muted" />{/snippet}
    {#snippet end()}<Button class="h-11 px-4" aria-label="{label}: {names(bots)}" onclick={press}>{label}</Button>{/snippet}
  </BotRow>
{/snippet}

<!-- The bots that are not listed, with the way back. -->
{#if hidden.length > 0}
  {@render row(t.teamCare.hiddenCount(hidden.length), hidden, t.teamCare.show, () =>
    void app.ask({ type: 'hide', agentIds: hidden.map((one) => one.id), hidden: false }),
  )}
{/if}
{#each retired as bot (bot.id)}
  {@render row(t.teamCare.hasRetired, [bot], t.teamCare.bringBack, () => void app.ask({ type: 'unretire', agentId: bot.id }))}
{/each}
