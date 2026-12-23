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

<div class="mt-auto flex flex-col gap-1.5">
  <h1 class="text-34 font-semibold text-balance max-mid:text-28">{t.firstUse.helpersTitle}</h1>
  <p class="text-16 text-muted">{t.firstUse.helpersNote(main)}</p>
</div>
<ul class="grid grid-cols-3 gap-3 max-mid:grid-cols-2">
  {#each ready as bot (bot.key)}
    {const words = $derived(t.firstUse.bots[bot.key])}
    {const chosen = $derived(helpers.chosen.includes(bot.key))}
    <li class="flex">
      <!-- The ring around the card is drawn inside, so that choosing does not move what is in it. -->
      <label class="relative flex w-full flex-col items-center gap-2.5 rounded-[26px] border border-line bg-card p-4 text-center has-checked:border-blue has-checked:shadow-[inset_0_0_0_1px_var(--blue)] has-focus-visible:outline-2 has-focus-visible:outline-blue">
        <input
          type="checkbox"
          class="absolute top-3 right-3 size-6 appearance-none rounded-full border-[1.5px] border-outline checked:border-0 checked:bg-blue"
          aria-label={words.name}
          value={bot.key}
          bind:group={helpers.chosen}
        />
        {#if chosen}<span class="pointer-events-none absolute top-3 right-3 flex size-6 items-center justify-center text-white"><Icon name="check" size={14} /></span>{/if}
        <Bot agent={bot} size={92} state={chosen ? 'done' : 'resting'} />
        <span class="flex flex-col">
          <span class="text-[calc(17px*var(--letters,1))] font-semibold">{words.name}</span>
          <span class="text-14 text-muted">{words.job}</span>
        </span>
      </label>
    </li>
  {/each}
  <li class="flex">
    <button
      type="button"
      class="flex min-h-52.5 w-full flex-col items-center justify-center gap-2.5 rounded-[26px] bg-field p-4 text-center max-mid:min-h-40"
      aria-expanded={helpers.own !== undefined}
      onclick={() => (helpers.own = helpers.own ? undefined : { name: '', does: '' })}
    >
      <span class="flex size-16 items-center justify-center rounded-full surface"><Icon name="plus" size={26} /></span>
      <span class="flex flex-col">
        <span class="text-[calc(17px*var(--letters,1))] font-semibold">{t.firstUse.own}</span>
        <span class="text-14 text-muted">{t.firstUse.ownNote}</span>
      </span>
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
