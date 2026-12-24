<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { Team, Workspace } from '../lib/protocol'
  import { CHATS, meetingHref } from '../lib/route'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import { iconNamed } from '../ui/named'
  import TeamTabs from './TeamTabs.svelte'

  type Props = { workspace: Workspace; team: Team; side: 'panel' | 'performance'; note?: string }
  let { workspace, team, side, note }: Props = $props()

  const app = useApp()
  const conversation = $derived(workspace.conversations.find((one) => one.id === team.conversationId))
</script>

<header class="flex flex-none flex-wrap items-center gap-3.5 px-7 pt-5.5 pb-3 max-mid:px-3 max-mid:pt-3">
  {#if narrow.current}<IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} href={CHATS} />{/if}
  <IconTile icon={iconNamed(team.icon)} tone={team.color} size={48} />
  <div class="min-w-40 flex-1">
    <h1 class="truncate text-22 font-semibold max-mid:text-18">{conversation?.title}</h1>
    {#if note}<p class="truncate text-13 text-muted">{note}</p>{/if}
  </div>
  <TeamTabs conversationId={team.conversationId} value={side} />
  {#if app.participates}
    <a class="flex h-11 flex-none items-center gap-2 rounded-full bg-strong px-4.5 font-medium text-on-strong" href={meetingHref(team.conversationId)}>
      <Icon name={more.phone} size={16} />{t.teams.meet}
    </a>
  {/if}
</header>
