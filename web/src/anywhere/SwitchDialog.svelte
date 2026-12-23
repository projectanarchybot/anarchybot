<script lang="ts">
  import { t } from '../lib/page-texts'
  import { CODE_DIGITS } from '../lib/session'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import CodeField from '../ui/CodeField.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import Window from '../ui/Window.svelte'
  import PlaceRow from './PlaceRow.svelte'

  type Props = {
    /** Turning on shows what it opens, and the address it will have. */
    on: boolean
    name?: string
    busy: boolean
    failure?: string
    onclose: () => void
    onconfirm: (code: string) => void
  }
  let { on, name, busy, failure, onclose, onconfirm }: Props = $props()

  let code = $state('')
</script>

<Window
  title={on ? t.places.turnOnTitle : t.places.turnOffTitle}
  {onclose}
  onsubmit={() => !busy && code.length === CODE_DIGITS && onconfirm(code)}
>
  {#if on}
    <p class="text-15 leading-[22px] text-muted">{t.places.turnOnText}</p>
    {#if name}
      <ul class="flex flex-col">
        <PlaceRow title={name} detail={t.places.willBe}>
          {#snippet start()}<IconTile icon={more.smartphone} tone="violet" />{/snippet}
        </PlaceRow>
      </ul>
    {/if}
  {/if}
  <CodeField bind:code label={t.places.windowCode} />
  <p class="text-13 text-muted">{t.places.noWindow}</p>
  {#if failure}<Alert>{failure}</Alert>{/if}
  {#snippet actions()}
    <Button look="quiet" onclick={onclose}>{t.places.notNow}</Button>
    <Button look="strong" type="submit" aria-busy={busy}>{on ? t.places.turnOn : t.places.turnOff}</Button>
  {/snippet}
</Window>
