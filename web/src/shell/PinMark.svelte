<script lang="ts">
  import { t } from '../lib/page-texts'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
</script>

<span class="flex flex-none text-muted">
  <Icon name={more.pin} size={13} /><span class="sr-only">{t.adjust.pinned}</span>
</span>
