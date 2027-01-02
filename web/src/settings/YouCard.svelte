<script module lang="ts">
  import { later } from '../lib/lazy'

  const dialog = later(() => import('./YouDialog.svelte'))
</script>

<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import Button from '../ui/Button.svelte'
  import Face from '../ui/Face.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import { marked } from './finding.svelte'

  const app = useApp()
  const face = $derived(app.faceOf())
  const src = $derived(face && app.faceAddress(face))
  const callsMe = $derived(app.myName)
  let editing = $state(false)
  const big = $derived(narrow.current ? 52 : 64)
</script>

<section class="flex flex-none items-center gap-3.5 rounded-3xl" aria-label={t.youCard.title} tabindex="-1" {@attach marked('voce')}>
  {#if src || face?.name}
    <Face name={face?.name ?? ''} color={face?.color} {src} size={big} />
  {:else}
    <span class="flex flex-none items-center justify-center rounded-full bg-field text-muted" style:width="{big}px" style:height="{big}px" aria-hidden="true">
      <Icon name={more.user} size={26} />
    </span>
  {/if}
  <div class="flex min-w-0 flex-1 flex-col">
    {#if face?.name}
      <h2 class="truncate text-22 font-semibold max-mid:text-18">{face.name}</h2>
      <p class="truncate text-13 text-muted">{narrow.current ? t.youCard.forBots(callsMe) : t.youCard.usedByBots(callsMe)}</p>
    {:else}
      <h2 class="text-18 font-semibold">{t.youCard.ask}</h2>
      <p class="text-13 text-muted">{t.youCard.askWhy}</p>
    {/if}
  </div>
  <Button class="flex h-11 flex-none items-center gap-2 px-4" onclick={() => (editing = true)}>
    {#if !narrow.current}<Icon name="pencil" size={16} />{/if}{face?.name ? t.youCard.edit : t.youCard.say}
  </Button>
</section>

{#if editing}
  {#await dialog() then { default: YouDialog }}
    <YouDialog onclose={() => (editing = false)} />
  {/await}
{/if}
