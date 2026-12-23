<script lang="ts">
  import { choosable } from '../lib/agents'
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'

  const app = useApp()
  /** Who the person talks to first, or else the first there is to talk to. */
  const talksTo = $derived(app.assistantId ?? choosable(app.workspace?.agents ?? [])[0]?.id)
</script>

{#if talksTo !== undefined}
  <section class="aside-card">
    <div class="flex items-center gap-3">
      <span class="flex size-10 flex-none items-center justify-center rounded-[14px] bg-field text-muted"><Icon name={more.ghost} size={20} /></span>
      <div class="min-w-0 flex-1">
        <h2 class="font-semibold leading-5">{t.about.unkept}</h2>
        <p class="text-13 text-muted">{t.about.unkeptNote}</p>
      </div>
    </div>
    <Button class="h-11 w-full" onclick={() => app.startUnkept(talksTo)}>{t.about.startUnkept}</Button>
  </section>
{/if}
