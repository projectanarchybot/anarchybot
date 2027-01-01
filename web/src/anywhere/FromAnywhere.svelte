<script lang="ts">
  import type { Snippet } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { now } from '../lib/clock.svelte'
  import { computerSaid } from '../lib/computer'
  import { capitalized, seenAt } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { AccountPlace } from '../lib/protocol'
  import Button from '../ui/Button.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import RemoveButton from '../ui/RemoveButton.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import Tag from '../ui/Tag.svelte'
  import type { Accounting } from './accounting.svelte'
  import { tileOf } from './device'
  import Lending from './Lending.svelte'
  import PlaceRow from './PlaceRow.svelte'

  type Props = {
    account: AccountPlace
    accounting: Accounting
    /** What else is wrong with reaching it, in rows. */
    children: Snippet
  }
  let { account, accounting, children }: Props = $props()

  const app = useApp()
  const ending = new Asking()
  const computer = $derived(computerSaid(app.workspace))

  /** Of the owner, and not of an extension: who came in through the account. */
  const devices = $derived(app.settings?.sessions.filter((one) => one.anywhere && !one.extension && !one.by) ?? [])
  const joined = $derived(account.name !== undefined)
  /** Reached through the account as far as is known, or to be taken out since someone may pretend to be it. */
  const reached = $derived(joined && (account.trouble !== 'offline' || account.strange))
  const trouble = $derived(account.trouble && t.places.accountTrouble(computer)[account.trouble])
  const detail = $derived.by(() => {
    if (account.strange) return t.places.strange(computer.this)
    if (trouble) return trouble
    if (!joined) return t.places.enterNote
    return account.preparing ? t.places.preparing : (account.account ?? '')
  })
</script>

<ul class="flex flex-col gap-3">
  <PlaceRow title={app.workspace?.serverName ?? capitalized(computer.this)} {detail}>
    {#snippet start()}
      {#if account.strange}
        <IconTile icon={more.warning} tone="orange" size={24} />
      {:else}
        <IconTile icon={more.server} tone="orange" />
      {/if}
    {/snippet}
    {#snippet end()}
      {#if !joined}
        {#if account.trouble && accounting.going}
          <Button look="quiet" class="h-11 px-3" onclick={() => accounting.notNow()}>{t.places.notNow}</Button>
        {:else}
          <Button class="h-11 px-4" aria-busy={accounting.asking.busy || accounting.going} onclick={() => accounting.join()}>{t.places.enter}</Button>
        {/if}
      {:else if !account.strange}
        <!-- Of one that may be pretended to be, the row says it, and it is left below. -->
        {#if account.trouble}
          <Tag tone="orange">{t.places.stopped}</Tag>
        {:else if account.preparing}
          <Spinner size={24} />
        {:else}
          <Tag tone="green">{t.places.on}</Tag>
        {/if}
      {/if}
    {/snippet}
  </PlaceRow>
  {#if joined}
    {#each devices as device (device.id)}
      <PlaceRow title={device.name} detail={device.current ? t.access.now : seenAt(device.at, now())}>
        {#snippet start()}<IconTile {...tileOf(device.name)} />{/snippet}
        {#snippet end()}
          {#if device.current}
            <Tag tone="blue">{t.you}</Tag>
          {:else}
            <RemoveButton
              label={t.places.end}
              title={t.access.endTitle(device.name)}
              text={t.places.comeBack}
              look="quiet"
              class="h-11 px-3"
              onremove={() => void ending.inTurn(device.id, () => app.change({ type: 'endSession', id: device.id }))}
            />
          {/if}
        {/snippet}
      </PlaceRow>
    {/each}
  {/if}
  {@render children()}
</ul>
{#if joined}
  <p class="text-13 text-muted">
    {account.trouble && !account.strange ? t.places.keeps(capitalized(computer.in)) : account.unchecked ? t.places.uncheckedNote : t.places.useElsewhere}
  </p>
  {#if account.lending}<Lending lending={account.lending} {accounting} />{/if}
  {#if reached}
    <Button look="quiet" class="h-11 self-end px-3" onclick={() => accounting.leave()}>{t.places.leave}</Button>
  {/if}
{/if}
