<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import { daysBetween, list } from '../lib/format'
  import { Newest } from '../lib/newest'
  import { t } from '../lib/page-texts'
  import type { SignedSite } from '../lib/protocol'
  import { shortSite } from '../sites/kept.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Confirm from '../ui/Confirm.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import SettingsCard from './SettingsCard.svelte'

  const app = useApp()
  const asking = new Asking()
  const newest = new Newest()
  let sites = $state.raw<SignedSite[]>()
  let leavingAll = $state(false)

  const change = (question: { type: 'signedInSites' } | { type: 'leaveSite'; site?: string }) =>
    asking.run(async () => {
      const answer = await newest.answer(app.ask(question), question.type === 'signedInSites')
      if (answer) sites = answer
    })
  void change({ type: 'signedInSites' })

  function detail({ agentIds, since, usedAt }: SignedSite): string {
    const bots = list(app.agentsOf(agentIds).map((agent) => agent.name))
    const now = roughNow()
    const when = daysBetween(usedAt, now) === 0 ? t.logins.usedToday : t.logins.since(daysBetween(since, now))
    return bots ? `${bots}, ${when}` : when
  }
</script>

<SettingsCard group="logins">
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  {#if !sites}
    {#if asking.busy}<div class="flex justify-center text-muted"><Spinner label={t.settingsPage.loading} /></div>{/if}
  {:else if sites.length === 0}
    <p class="text-muted">{t.logins.none}</p>
  {:else}
    <ul class="flex flex-col gap-1">
      {#each sites as one (one.site)}
        <li class="flex min-h-15 items-center gap-3">
          <span class="flex size-9 flex-none items-center justify-center rounded-full bg-field font-semibold uppercase" aria-hidden="true">{one.site[0]}</span>
          <span class="flex min-w-0 flex-1 flex-col [overflow-wrap:anywhere]">
            <span class="truncate leading-5 font-semibold" title={shortSite(one.site)}>{shortSite(one.site)}</span>
            <span class="text-13 leading-[18px] text-muted">{detail(one)}</span>
          </span>
          <Button class="h-11 px-4" aria-label={t.logins.leaveOf(one.site)} inert={asking.busy} onclick={() => void change({ type: 'leaveSite', site: one.site })}>{t.logins.leave}</Button>
        </li>
      {/each}
    </ul>
    <div>
      <Button look="quiet" class="h-11 px-2.5" inert={asking.busy} onclick={() => (leavingAll = true)}>{t.logins.leaveAll}</Button>
    </div>
  {/if}
</SettingsCard>

{#if leavingAll}
  <Confirm
    icon="trash"
    title={t.logins.leaveAllTitle}
    text={t.logins.leaveAllText}
    confirmLabel={t.logins.leaveAll}
    onconfirm={() => {
      leavingAll = false
      void change({ type: 'leaveSite' })
    }}
    oncancel={() => (leavingAll = false)}
  />
{/if}
