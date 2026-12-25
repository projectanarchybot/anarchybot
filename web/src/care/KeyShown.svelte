<script lang="ts">
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import Command from '../ui/Command.svelte'
  import Window from '../ui/Window.svelte'

  /** A key shown once, with the address it is used at. */
  type Props = { title: string; how: string; keyName: string; addressName: string; key: string; address: string; onclose: () => void }
  let { title, how, keyName, addressName, key: shown, address, onclose }: Props = $props()
</script>

<Window {title} {onclose}>
  <p>{how}</p>
  <div class="flex flex-col gap-1">
    <p class="font-medium">{keyName}</p>
    <Command command={shown} label={t.care.apps.copyKey} />
  </div>
  <div class="flex flex-col gap-1">
    <p class="font-medium">{addressName}</p>
    <Command command={address} label={t.care.apps.copyAddress} />
  </div>
  {#snippet actions()}
    <Button look="strong" onclick={onclose}>{t.close}</Button>
  {/snippet}
</Window>
