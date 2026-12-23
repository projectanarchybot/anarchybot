<script lang="ts">
  import { t } from '../lib/page-texts'
  import Field from '../ui/Field.svelte'
  import PeekInput from './PeekInput.svelte'
  import TextField from './TextField.svelte'

  type Props = { user: string; password: string; placeholder?: string; required?: boolean }
  let { user = $bindable(), password = $bindable(), placeholder, required = true }: Props = $props()
</script>

<!-- How someone signs in: asked the same way when it is kept and when a page wants it. -->
<TextField label={t.sites.user} bind:value={user} />
<Field label={t.sites.password}>
  {#snippet children(field)}
    <PeekInput {field} bind:value={password} {placeholder} {required} />
  {/snippet}
</Field>
