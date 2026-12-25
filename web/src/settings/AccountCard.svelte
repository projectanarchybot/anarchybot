<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import Ask from '../ui/Ask.svelte'
  import Button from '../ui/Button.svelte'
  import SettingsCard from './SettingsCard.svelte'

  /** Leaving this server for good, with what that takes and what stays. */
  const app = useApp()
  const asking = new Asking()

  let sure = $state(false)

  // The server ends the tab as it answers, so there is nothing to do with the answer.
  const erase = () => void asking.run(() => app.ask({ type: 'eraseAccount' }))
</script>

<SettingsCard group="conta">
  <p class="text-13 text-muted">{t.account.erased}</p>
  <p class="text-13 text-muted">{t.account.kept}</p>
  <Button class="h-10 w-full px-4.5 max-mid:h-11" onclick={() => (sure = true)}>{t.account.erase}</Button>
</SettingsCard>

{#if sure}
  <Ask title={t.account.sure} onclose={() => (sure = false)} accept={{ label: t.account.erase, asking, run: erase }}>
    <p class="text-muted">{t.account.erased}</p>
    <p class="text-muted">{t.account.kept}</p>
  </Ask>
{/if}
