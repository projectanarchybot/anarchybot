<script lang="ts">
  import { untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { t } from '../lib/page-texts'
  import type { PersonalData } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import { kept } from './kept.svelte'
  import TextField from './TextField.svelte'

  /** How to reach the person, or where they live. */
  type Props = { part: 'contact' | 'address'; details: PersonalData; onclose: () => void }
  let { part, details, onclose }: Props = $props()

  const PARTS = {
    contact: ['name', 'phone', 'email'],
    address: ['street', 'city', 'region', 'postcode'],
  } as const

  const app = useApp()
  const asking = new Asking()
  const written = $state(untrack(() => ({ ...details })))

  async function save() {
    if (await asking.run(() => kept.change(app, { type: 'putPersonalData', data: written }))) onclose()
  }
</script>

<Dialog title={t.sites[part]} submitLabel={t.sites.keepIt} width={420} busy={asking.busy} {onclose} onsubmit={() => void save()}>
  <div class="flex flex-col gap-3.5">
    {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
    {#each PARTS[part] as name (name)}
      <TextField label={t.sites[name]} bind:value={written[name]} maxlength={200} />
    {/each}
  </div>
</Dialog>
