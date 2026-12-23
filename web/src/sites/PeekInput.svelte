<script lang="ts">
  import type { FieldAttributes } from '../ui/Field.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'
  import SecretInput from '../ui/SecretInput.svelte'
  import { t } from '../lib/page-texts'

  type Props = { field: FieldAttributes; value: string; placeholder?: string; required?: boolean }
  let { field, value = $bindable(), ...rest }: Props = $props()

  let shown = $state(false)
</script>

<!-- A password the person may look at while they type it. -->
<span class="relative flex">
  <SecretInput {field} bind:value type={shown ? 'text' : 'password'} class="pr-14" {...rest} />
  <span class="absolute top-0.5 right-1.5 flex text-muted">
    <IconButton icon={more.eye} label={t.sites.show} size={44} pressed={shown} onclick={() => (shown = !shown)} />
  </span>
</span>
