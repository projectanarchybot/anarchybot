<script lang="ts">
  import { computerSaid } from '../lib/computer'
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Window from '../ui/Window.svelte'
  import type { Accounting } from './accounting.svelte'
  import { toSite } from './returning'
  import SwitchDialog from './SwitchDialog.svelte'

  type Props = { accounting: Accounting }
  let { accounting }: Props = $props()

  const app = useApp()
  const computer = $derived(computerSaid(app.workspace))

  const account = $derived(accounting.places?.account)
  const asking = $derived(accounting.asking)
  const url = $derived(account?.joining?.url)

  // Where the site is may take a moment to be known, without internet for as long as that lasts.
  $effect(() => {
    if (!url || !accounting.going) return
    accounting.going = false
    toSite(url)
  })
</script>

{#if accounting.open === 'join' && account && !account.name}
  <Window title={t.places.turning(computer).account.on} onclose={() => accounting.notNow()}>
    <p class="text-15 leading-[22px] text-muted">{t.places.turning(computer).account.text}</p>
    <p class="text-muted">{t.places.hosted}</p>
    {#if account.trouble}<Alert>{t.places.accountTrouble(computer)[account.trouble]}</Alert>{/if}
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    {#snippet actions()}
      <Button look="quiet" onclick={() => accounting.notNow()}>{t.places.notNow}</Button>
    {/snippet}
  </Window>
{:else if accounting.open === 'leave'}
  <SwitchDialog on={false} of="account" onclose={() => (accounting.open = undefined)} />
{/if}
