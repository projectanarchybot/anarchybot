<script lang="ts">
  import { narrow } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import RowMenu from '../ui/RowMenu.svelte'

  type Props = { name: string; onedit: () => void; onforget: () => void }
  let { name, onedit, onforget }: Props = $props()
</script>

<!-- What can be done with one thing kept. -->
<RowMenu
  label={t.sites.more(name)}
  size={narrow.current ? 44 : 36}
  items={[
    { name: t.sites.edit, chosen: onedit },
    { name: t.sites.forget, danger: true, chosen: onforget },
  ]}
/>
