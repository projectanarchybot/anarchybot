<script lang="ts">
  import { computerSaid } from '../lib/computer'
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import { CODE_DIGITS } from '../lib/session'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import CodeField from '../ui/CodeField.svelte'
  import CopyField from '../ui/CopyField.svelte'
  import Spinner from '../ui/Spinner.svelte'
  import Window from '../ui/Window.svelte'
  import type { Accounting } from './accounting.svelte'
  import SwitchDialog from './SwitchDialog.svelte'

  type Props = { accounting: Accounting }
  let { accounting }: Props = $props()

  const app = useApp()
  const computer = $derived(computerSaid(app.workspace))

  const places = $derived(accounting.places)
  const account = $derived(places?.account)
  const asking = $derived(accounting.asking)
  const joining = $derived(account?.joining)

  let code = $state('')

  // Confirmed on the site: there is nothing more to compare.
  $effect(() => {
    if (accounting.open === 'join' && account?.name) accounting.open = undefined
  })

  /** With the code to compare there, the site is opened; before it, the code is asked for. */
  function go() {
    if (joining) return void window.open(joining.url, '_blank', 'noopener')
    if (asking.busy || (places?.needsCode && code.length < CODE_DIGITS)) return
    void accounting.ask({ type: 'joinAccount', ...(places?.needsCode && { code }) })
  }
</script>

{#if accounting.open === 'join' && account && !account.name}
  <Window title={t.places.turning(computer).account.on} onclose={() => accounting.notNow()} onsubmit={go}>
    <p class="text-15 leading-[22px] text-muted">{t.places.turning(computer).account.text}</p>
    {#if joining?.code}
      <CopyField value="{joining.code.slice(0, 3)} {joining.code.slice(3)}" text={joining.url} label={t.people.copyLink} aria-label={t.places.joinCode} />
      <p class="text-13 text-muted">{t.places.joinCheck}</p>
    {:else if joining}
      <CopyField value={joining.url} text={joining.url} label={t.people.copyLink} aria-label={t.people.copyLink} />
    {:else if places?.needsCode}
      <CodeField bind:code label={t.places.windowCode} />
      <p class="text-13 text-muted">{t.places.noWindow}</p>
    {:else if asking.busy}
      <Spinner label={t.settingsPage.loading} />
    {/if}
    {#if account.trouble}<Alert>{t.places.accountTrouble(computer)[account.trouble]}</Alert>{/if}
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    {#snippet actions()}
      <Button look="quiet" onclick={() => accounting.notNow()}>{t.places.notNow}</Button>
      <Button look="strong" type="submit" aria-busy={asking.busy}>{joining ? t.places.openSite : t.places.turnOn}</Button>
    {/snippet}
  </Window>
{:else if accounting.open === 'leave'}
  <SwitchDialog
    on={false}
    of="account"
    busy={asking.busy}
    failure={asking.failure}
    onclose={() => (accounting.open = undefined)}
    onconfirm={(code) => void accounting.ask({ type: 'leaveAccount', code }).then((left) => left && (accounting.open = undefined))}
  />
{/if}
