<script lang="ts">
  import { onMount } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { longDay } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { OwnState, Question } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import EraseAccount from './EraseAccount.svelte'
  import SettingsCard from './SettingsCard.svelte'

  /** Leaving this server for good, with what that takes, what stays and what can be taken along. */

  const app = useApp()
  const asking = new Asking()

  let own = $state.raw<OwnState>()

  const ask = (question: Extract<Question, { type: 'ownData' | 'stay' }>) => asking.run(async () => (own = await app.ask(question)))
  /** The browser takes it from there: the answer is a file, and the page stays. */
  const take = () => void asking.run(async () => location.assign(await app.ask({ type: 'takeOwnData' })))

  onMount(() => void ask({ type: 'ownData' }))
</script>

<SettingsCard group="conta">
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
  {#if own?.leavesAt}
    <p class="text-13" role="status">{t.account.leaving(longDay(own.leavesAt))}</p>
    <Button look="strong" class="h-10 w-full px-4.5 max-mid:h-11" inert={asking.busy} onclick={() => void ask({ type: 'stay' })}>{t.account.stay}</Button>
  {:else}
    <p class="text-13 text-muted">{t.account.erased}</p>
    <p class="text-13 text-muted">{t.account.kept}</p>
  {/if}
  <Button class="h-10 w-full px-4.5 max-mid:h-11" inert={asking.busy} onclick={take}>{t.account.data}</Button>
  {#if own && !own.leavesAt}
    <EraseAccount class="h-10 w-full px-4.5 max-mid:h-11" onasked={(state) => (own = state)} />
  {/if}
</SettingsCard>
