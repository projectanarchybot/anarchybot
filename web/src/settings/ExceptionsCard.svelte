<script lang="ts">
  import NoticeDialog from '../inside/NoticeDialog.svelte'
  import { choosable } from '../lib/agents'
  import { useApp } from '../lib/app.svelte'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import type { NoticeChoice } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import ItemRow from './ItemRow.svelte'
  import SettingsCard from './SettingsCard.svelte'

  /** The bots a person is told of in their own way, whatever the channels say. */
  const app = useApp()
  /** Asked again after a change here, and when what is muted changes elsewhere. */
  let changed = $state(0)
  const choices = latest(() => {
    void app.order
    void changed
    return () => app.ask({ type: 'noticeChoices' })
  })

  const bots = $derived(choosable(app.workspace?.agents ?? []))
  const own = $derived((choices.value ?? []).flatMap((choice) => bots.filter((bot) => bot.id === choice.agentId).map((bot) => ({ bot, choice }))))
  const others = $derived(bots.filter((bot) => !choices.value?.some((choice) => choice.agentId === bot.id)))
  /** The exception being changed, or `new` for one being added. */
  let open = $state.raw<NoticeChoice | 'new'>()
  const close = () => (open = undefined)
</script>

<SettingsCard group="excecoes">
  {#if choices.failure}<Alert>{choices.failure}</Alert>{/if}
  <ul class="flex flex-col gap-2">
    {#each own as { bot, choice } (bot.id)}
      <ItemRow title={bot.name} detail={t.inside.aboutNames[choice.about]}>
        {#snippet start()}<Bot agent={bot} size={32} />{/snippet}
        {#snippet end()}
          <Button class="h-9 px-3.5 max-mid:h-11" aria-label={`${t.settingsPage.change}: ${bot.name}`} onclick={() => (open = choice)}>{t.settingsPage.change}</Button>
        {/snippet}
      </ItemRow>
    {/each}
    {#if choices.value && others.length > 0}
      <ItemRow title={t.notices.exceptions.add} detail="" wholeTitle>
        {#snippet end()}
          <Button class="h-9 px-3.5 max-mid:h-11" aria-label={`${t.settingsPage.select}: ${t.notices.exceptions.add}`} onclick={() => (open = 'new')}>{t.settingsPage.select}</Button>
        {/snippet}
      </ItemRow>
    {/if}
  </ul>
</SettingsCard>

{#if open === 'new'}
  <NoticeDialog among={others} about="waiting" exception onchosen={() => changed++} onclose={close} />
{:else if open}
  <NoticeDialog agentId={open.agentId} about={open.about} exception removable onchosen={() => changed++} onclose={close} />
{/if}
