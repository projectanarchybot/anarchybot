<script lang="ts">
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import type { BrowserSession } from './session.svelte'

  let { session }: { session: BrowserSession } = $props()
</script>

{#if !session.there}<Alert>{t.browser.lost}</Alert>{/if}
{#if session.wrong}<Alert>{t.browser.notAddress}</Alert>{/if}
{#if session.page.homeGone}<Alert>{t.browser.homeGone(session.page.homeGone)}</Alert>{/if}
<!-- How the last press went, where it is heard. -->
<div class="flex-none px-4 text-13 text-muted" role="status">
  {#if session.note}<p class="py-2">{session.note}</p>{/if}
  {#if session.copied}<pre class="command mb-2 max-h-40 select-all">{session.copied}</pre>{/if}
</div>
