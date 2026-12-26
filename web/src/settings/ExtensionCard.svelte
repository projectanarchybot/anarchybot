<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { Pairing } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import CopyButton from '../ui/CopyButton.svelte'
  import SettingsCard from './SettingsCard.svelte'

  const app = useApp()
  const asking = new Asking()
  /** With an account, the extension enters with it, in the tab of this page. */
  const byAccount = $derived(app.workspace?.anywhere !== undefined)
  const steps = $derived(byAccount ? [...t.extension.steps.slice(0, -1), t.extension.enter] : t.extension.steps)

  /** Good once and for a little while: gone with the screen. */
  let pairing = $state<Pairing>()

  const ask = () => void asking.run(async () => (pairing = await app.ask({ type: 'linkExtension' })))
</script>

<SettingsCard group="extensao">
  <p class="text-13 text-muted">{t.extension.what}</p>
  <ol class="flex list-decimal flex-col gap-1.5 pl-4.5 text-13">
    {#each steps as step (step)}
      <li>{step}</li>
    {/each}
  </ol>
  <p class="text-13 text-muted">{t.extension.learn}</p>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  <div class="flex flex-col gap-2" role="status">
    {#if pairing}
      <div class="flex min-h-13 items-center gap-2 rounded-[18px] bg-field py-1.5 pr-1.5 pl-3.5">
        <!-- Read and typed as it is: all of it is shown. -->
        <p class="flex min-w-0 flex-1 flex-col">
          <span class="text-13 text-muted">{t.extension.address}</span>
          <span class="font-semibold break-all">{pairing.url}</span>
        </p>
        <CopyButton text={pairing.url ?? ''} />
      </div>
      <p class="flex items-baseline gap-2 px-3.5">
        <span class="text-13 text-muted">{t.extension.code}</span>
        <span class="text-28 font-semibold tracking-widest tabular-nums">{pairing.code}</span>
      </p>
      <p class="text-13 text-muted">{t.extension.once}</p>
    {/if}
  </div>
  {#if !byAccount}
    <Button class="h-10 w-full px-4.5 max-mid:h-11" onclick={ask}>{t.extension.link}</Button>
  {/if}
</SettingsCard>
