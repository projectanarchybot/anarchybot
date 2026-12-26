<script lang="ts">
  import { computerSaid } from '../lib/computer'
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import { CODE_DIGITS } from '../lib/session'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import CodeField from '../ui/CodeField.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import Window from '../ui/Window.svelte'
  import { Asking } from '../lib/asking.svelte'
  import PlaceRow from './PlaceRow.svelte'
  import { Proof } from './proof.svelte'
  import ProofNote from './ProofNote.svelte'
  import type { Address } from './switching.svelte'

  type Props = {
    /** Turning on shows what it opens, and the address it will have. */
    on: boolean
    /** Which address, starting with the computer, keeping it awake, or the account. */
    of: Address | 'computer' | 'awake' | 'account'
    name?: string
    busy: boolean
    failure?: string
    onclose: () => void
    onconfirm: (code: string) => void
  }
  let { on, of, name, busy, failure, onclose, onconfirm }: Props = $props()

  const app = useApp()
  const computer = $derived(computerSaid(app.workspace))

  let code = $state('')
  const words = $derived(t.places.turning(computer)[of])

  const proof = new Proof(app)
  const proving = new Asking()

  /** What the site of the account is asked to say yes to. */
  const command = () =>
    of === 'account' ? ({ type: 'leaveAccount' } as const) : ({ type: ({ computer: 'setAutostart', awake: 'setAwake', devices: 'setPrivate', house: 'setNetwork' } as const)[of], on } as const)

  function confirm() {
    if (proof.byAccount) void proving.run(() => proof.go(command()))
    else if (!busy && code.length === CODE_DIGITS) onconfirm(code)
  }
</script>

<Window
  title={on ? words.on : words.off}
  {onclose}
  onsubmit={confirm}
>
  {#if on}
    <p class="text-15 leading-[22px] text-muted">{words.text}</p>
    {#if name}
      <ul class="flex flex-col">
        <PlaceRow title={name} detail={t.places.willBe}>
          {#snippet start()}<IconTile {...of === 'house' ? { icon: 'wifi', tone: 'blue' } : { icon: more.smartphone, tone: 'violet' }} />{/snippet}
        </PlaceRow>
      </ul>
    {/if}
  {/if}
  {#if proof.byAccount}
    <ProofNote {proof} />
    {#if proving.failure}<Alert>{proving.failure}</Alert>{/if}
  {:else}
    <CodeField bind:code label={t.places.windowCode} />
    <p class="text-13 text-muted">{t.places.noWindow}</p>
  {/if}
  {#if failure}<Alert>{failure}</Alert>{/if}
  {#snippet actions()}
    <Button look="quiet" onclick={onclose}>{t.places.notNow}</Button>
    <Button look="strong" type="submit" aria-busy={busy || proving.busy || proof.offline}>{proof.byAccount ? t.places.prove : on ? t.places.turnOn : t.places.turnOff}</Button>
  {/snippet}
</Window>
