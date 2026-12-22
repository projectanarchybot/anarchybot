<script lang="ts">
  import type { Workspace } from './lib/protocol'
  import { useApp } from './lib/app.svelte'
  import { sectionsFor } from './lib/sections'
  import { t } from './lib/texts'
  import SectionPage from './SectionPage.svelte'
  import LinkRow from './ui/LinkRow.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
</script>

<SectionPage title={t.more}>
  <ul class="flex flex-col gap-3">
    {#each sectionsFor(app.simple) as section (section.page)}
      <li class="rounded-3xl surface">
        <LinkRow href={section.href} icon={section.icon} tone={section.tone} title={section.label} note={section.note(workspace)} />
      </li>
    {/each}
  </ul>
</SectionPage>
