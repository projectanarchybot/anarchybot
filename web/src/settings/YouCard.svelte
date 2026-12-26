<script module lang="ts">
  import { later } from '../lib/lazy'

  const dialog = later(() => import('./YouDialog.svelte'))
</script>

<script lang="ts">
  import { useApp } from '../lib/app.svelte'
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
</script>

<section class="surface flex flex-none items-center gap-3.5 rounded-3xl p-4.5" aria-label={t.youCard.title} tabindex="-1" {@attach marked('voce')}>
  {#if src || face?.name}
    <Face name={face?.name ?? ''} color={face?.color} {src} size={56} />
  {:else}
    <span class="flex size-14 flex-none items-center justify-center rounded-full bg-field text-muted" aria-hidden="true">
      <Icon name={more.user} size={26} />
    </span>
  {/if}
  <div class="flex min-w-0 flex-1 flex-col">
    {#if face?.name}
      <h2 class="truncate text-17 font-semibold">{face.name}</h2>
      <p class="truncate text-13 text-muted">{t.youCard.forBots(callsMe)}</p>
    {:else}
      <h2 class="text-17 font-semibold">{t.youCard.ask}</h2>
      <p class="text-13 text-muted">{t.youCard.askWhy}</p>
    {/if}
  </div>
  <Button class="h-11 px-4" onclick={() => (editing = true)}>{face?.name ? t.youCard.edit : t.youCard.say}</Button>
</section>

{#if editing}
  {#await dialog() then { default: YouDialog }}
    <YouDialog onclose={() => (editing = false)} />
  {/await}
{/if}
