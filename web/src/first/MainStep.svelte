<script lang="ts">
  import LookPicker from '../agents/LookPicker.svelte'
  import type { NameProblem } from '../lib/agents'
  import { t } from '../lib/page-texts'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Field from '../ui/Field.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import type { Main } from './choices'

  type Props = { main: Main; nameError: NameProblem | undefined; onnext: () => void }
  let { main = $bindable(), nameError, onnext }: Props = $props()
</script>

<form
  class="flex flex-1 flex-col gap-5"
  novalidate
  onsubmit={(event) => {
    event.preventDefault()
    onnext()
  }}
>
  <h1 class="text-34 font-semibold text-balance max-mid:text-28">{t.firstUse.mainTitle}</h1>
  <div class="flex items-center gap-5 max-mid:flex-col">
    <Bot agent={main} size={148} state="listening" />
    <LookPicker bind:shape={main.shape} bind:color={main.color} />
  </div>
  <Field label={t.form.name} error={nameError && t.form.nameProblem[nameError]}>
    {#snippet children(field)}
      <input class="control h-12 max-mid:text-16" autocomplete="off" {...field} bind:value={main.name} />
    {/snippet}
  </Field>
  <div class="flex flex-col gap-2">
    <span class="font-medium">{t.form.talk}</span>
    <Segmented
      label={t.form.talk}
      fill
      options={(['short', 'explained', 'warm'] as const).map((value) => ({ value, label: t.form.talkNames[value] }))}
      bind:value={main.talk}
    />
  </div>
  <Field label={t.firstUse.callsMe}>
    {#snippet children(field)}
      <input class="control h-12 max-mid:text-16" autocomplete="given-name" {...field} bind:value={main.callsMe} />
    {/snippet}
  </Field>
  <div class="mt-auto flex justify-end">
    <Button look="strong" type="submit" class="h-12 px-6">{t.firstUse.next}</Button>
  </div>
</form>
