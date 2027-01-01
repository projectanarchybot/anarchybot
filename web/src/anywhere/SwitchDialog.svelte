<script lang="ts">
  import { computerSaid } from '../lib/computer'
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Window from '../ui/Window.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { Proof } from './proof.svelte'
  import ProofNote from './ProofNote.svelte'

  type Props = {
    /** Turning on shows what it does. */
    on: boolean
    /** Starting with the computer, keeping it awake, or the account. */
    of: 'computer' | 'awake' | 'account'
    onclose: () => void
  }
  let { on, of, onclose }: Props = $props()

  const app = useApp()
  const computer = $derived(computerSaid(app.workspace))
  const words = $derived(t.places.turning(computer)[of])

  const proof = new Proof(app)
  const proving = new Asking()

  /** What the site of the account is asked to say yes to. */
  const command = () =>
    of === 'account' ? ({ type: 'leaveAccount' } as const) : ({ type: ({ computer: 'setAutostart', awake: 'setAwake' } as const)[of], on } as const)

  function confirm() {
    if (proof.byAccount) void proving.run(() => proof.go(command()))
  }
</script>

<Window
  title={on ? words.on : words.off}
  {onclose}
  onsubmit={confirm}
>
  {#if on}
    <p class="text-15 leading-[22px] text-muted">{words.text}</p>
  {/if}
  <ProofNote {proof} />
  {#if proving.failure}<Alert>{proving.failure}</Alert>{/if}
  {#snippet actions()}
    <Button look="quiet" onclick={onclose}>{t.places.notNow}</Button>
    {#if proof.byAccount}
      <Button look="strong" type="submit" aria-busy={proving.busy || proof.offline}>{t.places.prove}</Button>
    {/if}
  {/snippet}
</Window>
