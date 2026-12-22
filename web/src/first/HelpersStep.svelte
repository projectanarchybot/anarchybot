<script lang="ts">
  import { t } from '../lib/page-texts'
  import type { ReadyBot } from '../lib/protocol'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Field from '../ui/Field.svelte'
  import Icon from '../ui/Icon.svelte'
  import type { Helpers } from './choices'

  type Props = { main: string; ready: ReadyBot[]; helpers: Helpers; onback: () => void; onnext: () => void }
  let { main, ready, helpers = $bindable(), onback, onnext }: Props = $props()

  const count = $derived(helpers.chosen.length + (helpers.own?.name.trim() ? 1 : 0))

  function later() {
    helpers = { chosen: [], own: undefined }
    onnext()
  }
</script>

<div class="flex flex-col gap-1.5">
  <h1 class="text-34 font-semibold text-balance max-mid:text-28">{t.firstUse.helpersTitle}</h1>
  <p class="text-16 text-muted">{t.firstUse.helpersNote(main)}</p>
</div>
<ul class="grid grid-cols-3 gap-3 max-mid:grid-cols-2">
  {#each ready as bot (bot.key)}
    {const words = $derived(t.firstUse.bots[bot.key])}
    <li class="flex">
      <label class="relative flex w-full flex-col items-center gap-2.5 rounded-[26px] border border-line bg-card p-4 text-center has-checked:border-2 has-checked:border-blue has-focus-visible:outline-2 has-focus-visible:outline-blue">
        <input type="checkbox" class="absolute top-3 right-3 size-6 accent-blue" aria-label={words.name} value={bot.key} bind:group={helpers.chosen} />
        <Bot agent={bot} size={92} />
        <span class="text-18 font-semibold">{words.name}</span>
        <span class="text-muted">{words.job}</span>
      </label>
    </li>
  {/each}
  <li class="flex">
    <button
      type="button"
      class="flex min-h-40 w-full flex-col items-center justify-center gap-2.5 rounded-[26px] bg-field p-4 text-center"
      aria-expanded={helpers.own !== undefined}
      onclick={() => (helpers.own = helpers.own ? undefined : { name: '', does: '' })}
    >
      <span class="flex size-16 items-center justify-center rounded-full surface"><Icon name="plus" size={26} /></span>
      <span class="text-18 font-semibold">{t.firstUse.own}</span>
      <span class="text-muted">{t.firstUse.ownNote}</span>
    </button>
  </li>
</ul>
{#if helpers.own}
  <div class="grid gap-3 mid:grid-cols-2">
    <Field label={t.form.name}>
      {#snippet children(field)}
        <input class="control h-12 max-mid:text-16" autocomplete="off" {...field} bind:value={helpers.own!.name} />
      {/snippet}
    </Field>
    <Field label={t.form.does}>
      {#snippet children(field)}
        <input class="control h-12 max-mid:text-16" autocomplete="off" {...field} bind:value={helpers.own!.does} />
      {/snippet}
    </Field>
  </div>
{/if}
<div class="mt-auto flex flex-wrap gap-2">
  <Button class="h-12 px-5" onclick={onback}>{t.back}</Button>
  <span class="flex-1"></span>
  <Button look="quiet" class="h-12 px-4" onclick={later}>{t.firstUse.later}</Button>
  <Button look="strong" class="h-12 px-6" onclick={onnext}>{t.firstUse.goOn(count)}</Button>
</div>
