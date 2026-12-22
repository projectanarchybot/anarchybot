<script lang="ts">
  import { narrow } from './lib/app.svelte'
  import type { Workspace } from './lib/protocol'
  import { sections } from './lib/sections'
  import { t } from './lib/texts'
  import Tabs from './Tabs.svelte'
  import LinkRow from './ui/LinkRow.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()
</script>

<div class="flex min-h-0 min-w-0 flex-1 flex-col max-mid:h-full">
  <main class="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-4 py-3 mid:rounded-[24px] mid:surface mid:p-7">
    <h1 class="text-28 font-semibold">{t.more}</h1>
    <ul class="flex flex-col gap-3">
      {#each sections as section (section.page)}
        <li class="rounded-3xl surface">
          <LinkRow href={section.href} icon={section.icon} tone={section.tone} title={section.label} note={section.note(workspace)} />
        </li>
      {/each}
    </ul>
  </main>
  {#if narrow.current}<Tabs />{/if}
</div>
