<script lang="ts">
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import Command from '../ui/Command.svelte'
  import Window from '../ui/Window.svelte'
  import Steps from './Steps.svelte'

  type Props = { onclose: () => void }
  let { onclose }: Props = $props()
</script>

<Window title={t.places.serverTitle} {onclose}>
  <div class="flex flex-col gap-3">
    <Steps steps={t.places.serverSteps.slice(0, 2)} />
    <Command command="sh install-server.sh" />
    <Steps steps={t.places.serverSteps.slice(2)} from={3} />
  </div>
  {#snippet actions()}
    <Button look="quiet" onclick={onclose}>{t.close}</Button>
  {/snippet}
</Window>
