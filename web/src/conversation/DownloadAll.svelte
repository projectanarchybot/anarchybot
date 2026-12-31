<!-- The files of one message in one, for who would take them all. -->
<script lang="ts">
  import { t } from '../lib/page-texts'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'

  let { count, href }: { count: number; href: string } = $props()
</script>

{#if count > 1}
  <a class="finger inline-flex h-11 items-center gap-2 self-start rounded-full px-4 font-medium surface" {href} download={t.conversing.zipName}>
    <Icon name={more.download} size={16} />{t.conversing.saveAll}
  </a>
{/if}
