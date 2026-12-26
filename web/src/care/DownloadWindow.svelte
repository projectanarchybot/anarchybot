<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import SwitchRow from '../settings/general/SwitchRow.svelte'
  import PeekInput from '../sites/PeekInput.svelte'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import Field from '../ui/Field.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import BotRow from './BotRow.svelte'

  type Props = { onclose: () => void }
  let { onclose }: Props = $props()

  const app = useApp()
  const asking = new Asking()
  let locked = $state(true)
  let password = $state('')

  function download() {
    void asking.run(async () => {
      const { address } = await app.ask({ type: 'downloadCopy', ...(locked && { password }) })
      location.assign(address)
      onclose()
    })
  }
</script>

<Dialog title={t.download.title} width={420} submitLabel={t.download.go} busy={asking.busy} {onclose} onsubmit={download}>
  <div class="flex flex-col gap-3">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    <ul><SwitchRow title={t.download.lock} help={t.download.lockNote} on={locked} set={(on) => (locked = on)} /></ul>
    {#if locked}
      <Field label={t.download.password}>
        {#snippet children(field)}<PeekInput {field} bind:value={password} required />{/snippet}
      </Field>
      <BotRow title={t.download.lost} detail={t.download.lostNote} wrap>
        {#snippet lead()}<IconTile icon={more.key} tone="yellow" />{/snippet}
      </BotRow>
    {/if}
  </div>
</Dialog>
