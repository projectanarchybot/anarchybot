<script lang="ts">
  import { narrow } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
</script>

<div class="flex items-start gap-3 rounded-[22px] border border-line bg-card p-4" role="note">
  <Icon name={more.ghost} size={20} class="text-muted" />
  <div class="min-w-0 flex-1">
    <p class="font-semibold">{t.about.nothingStays}</p>
    {#if !narrow.current}<p class="mb-3 border-b border-line pb-3 text-13 text-muted">{t.about.goesWhenEnded}</p>{/if}
    <p class="text-13 text-muted">{t.about.company}</p>
  </div>
</div>
