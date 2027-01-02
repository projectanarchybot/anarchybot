<script lang="ts">
  import Icon from './Icon.svelte'
  import { more } from './moreIcons'

  /** The way to a page of somebody else, which opens in a tab of its own. */
  type Props = { href: string | undefined; label: string; class?: string; onclick?: () => void }
  let { href, label, class: extra, onclick }: Props = $props()
</script>

<a class={['surface flex h-11 items-center gap-2 self-start rounded-full px-4 font-medium', extra]} {href} target="_blank" rel="noopener noreferrer" {onclick}>
  {label}<Icon name={more.arrowUpRight} size={16} />
</a>
