<script lang="ts">
  import NoticeDialog from '../inside/NoticeDialog.svelte'
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { NoticeChoice } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import { exceptionsOf } from './exceptions.svelte'
  import ItemRow from './ItemRow.svelte'
  import RowsCard from './RowsCard.svelte'

  const app = useApp()
  let changed = $state(0)
  const exceptions = exceptionsOf(app, () => changed)
  /** The exception being changed, or `new` for one being added. */
  let open = $state.raw<NoticeChoice | 'new'>()
  const close = () => (open = undefined)
</script>

<RowsCard name="excecoes" title={t.settingsPage.groups.excecoes}>
  {#if exceptions.failure}<li class="py-2"><Alert>{exceptions.failure}</Alert></li>{/if}
  {#each exceptions.own as { bot, choice } (bot.id)}
    <ItemRow title={bot.name} detail={t.inside.aboutNames[choice.about]} wrap>
      {#snippet start()}<Bot agent={bot} size={32} />{/snippet}
      {#snippet end()}
        <Button class="h-11 flex-none px-4" aria-label={`${t.settingsPage.change}: ${bot.name}`} onclick={() => (open = choice)}>{t.settingsPage.change}</Button>
      {/snippet}
    </ItemRow>
  {/each}
  {#if exceptions.answered && exceptions.others.length > 0}
    <ItemRow title={t.notices.exceptions.add} detail="" wholeTitle>
      {#snippet end()}
        <Button class="flex h-11 flex-none items-center gap-2 px-4" aria-label={`${t.settingsPage.select}: ${t.notices.exceptions.add}`} onclick={() => (open = 'new')}>
          <Icon name="plus" size={16} />{t.settingsPage.select}
        </Button>
      {/snippet}
    </ItemRow>
  {/if}
</RowsCard>

{#if open === 'new'}
  <NoticeDialog among={exceptions.others} about="waiting" exception onchosen={() => changed++} onclose={close} />
{:else if open}
  <NoticeDialog agentId={open.agentId} about={open.about} exception removable onchosen={() => changed++} onclose={close} />
{/if}
