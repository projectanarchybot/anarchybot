<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import Ask from '../ui/Ask.svelte'
  import Button from '../ui/Button.svelte'

  /** The button that erases the account of who is on the screen, and what is asked before. */
  let { look, class: extra }: { look?: 'quiet'; class: string } = $props()

  const app = useApp()
  const asking = new Asking()

  let sure = $state(false)

  // The server ends the tab as it answers, so there is nothing to do with the answer.
  const erase = () => void asking.run(() => app.ask({ type: 'eraseAccount' }))
</script>

<Button {look} class={extra} onclick={() => (sure = true)}>{t.account.erase}</Button>

{#if sure}
  <Ask title={t.account.sure} onclose={() => (sure = false)} accept={{ label: t.account.erase, asking, run: erase }}>
    <p class="text-muted">{t.account.erased}</p>
    <p class="text-muted">{t.account.kept}</p>
  </Ask>
{/if}
