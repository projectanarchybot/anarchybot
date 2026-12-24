<!-- A key just made and where it opens: shown this once, and gone with the window. -->
<script lang="ts">
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import Command from '../ui/Command.svelte'
  import Window from '../ui/Window.svelte'

  type Props = { title: string; made: { key: string; address: string }; onclose: () => void }
  let { title, made, onclose }: Props = $props()
</script>

<Window {title} {onclose}>
  <p>{t.care.apps.made}</p>
  <div class="flex flex-col gap-1">
    <p class="font-medium">{t.care.apps.key}</p>
    <Command command={made.key} label={t.care.apps.copyKey} />
  </div>
  <div class="flex flex-col gap-1">
    <p class="font-medium">{t.care.apps.address}</p>
    <Command command={made.address} label={t.care.apps.copyAddress} />
  </div>
  {#snippet actions()}
    <Button look="strong" onclick={onclose}>{t.close}</Button>
  {/snippet}
</Window>
