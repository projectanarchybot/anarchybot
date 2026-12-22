<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'

  type Props = { class?: string; disabled?: boolean }
  let { class: extra = 'h-10 px-4.5 max-mid:h-11', disabled = false }: Props = $props()

  const app = useApp()
</script>

{#if app.participates}
  <Button class="flex items-center justify-center gap-2 {extra}" {disabled} onclick={() => (app.assembling = true)}>
    <Icon name="sparkle" />{t.team.assemble}
  </Button>
{/if}
