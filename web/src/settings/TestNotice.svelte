<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { Trial } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'

  /** A notice to try the places with: it says where it arrived and, where it did not, why. */
  const app = useApp()
  const asking = new Asking()
  let trials = $state.raw<Trial[]>([])
  let sending = $state(false)

  const placeOf = ({ way, here }: Trial) => t.notices.places[way === 'push' ? (here ? 'here' : 'other') : way]

  async function send() {
    sending = true
    trials = []
    await asking.run(async () => (trials = await app.ask({ type: 'testNotices', language: window.language })))
    sending = false
  }
</script>

<Button class="h-11 self-start px-4.5" inert={sending} onclick={() => void send()}>{sending ? t.notices.testing : t.notices.test}</Button>
{#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
<!-- There before the answer, so that a screen reader hears it arrive. -->
<div class="flex flex-col gap-1 text-13 empty:hidden" role="status">
  {#each trials as trial (trial)}
    <p class={trial.why ? 'text-red-ink' : 'text-muted'}>{trial.why ? t.notices.missed(placeOf(trial), t.notices.missedWhy[trial.why]) : t.notices.arrived(placeOf(trial))}</p>
  {/each}
</div>
