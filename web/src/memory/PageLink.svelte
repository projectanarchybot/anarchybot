<script lang="ts">
  import { newPageHref, pageHref } from '../lib/route'
  import { t } from '../lib/page-texts'
  import { titleKey } from './titles'

  type Props = { title: string; titles: Map<string, string> }
  let { title, titles }: Props = $props()

  const id = $derived(titles.get(titleKey(title)))
</script>

<!-- A link to a page nobody wrote yet offers to write it. -->
{#if id}
  <a class="text-blue-ink underline underline-offset-3" href={pageHref(id)}>{title}</a>
{:else}
  <a class="text-muted underline decoration-dashed underline-offset-3" href={newPageHref(title)} title={t.memoryPage.missingPage(title)}>
    {title}<span class="sr-only">: {t.memoryPage.missingPage(title)}</span>
  </a>
{/if}
