<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import { newAgentHref } from '../lib/route'
  import AddLink from './AddLink.svelte'
  import Icon from './Icon.svelte'

  /** `bare` where the screen has its own way to make one. `onfollow` closes what would stay over the form. */
  type Props = { bare?: boolean; onfollow?: () => void }
  let { bare = false, onfollow }: Props = $props()

  const app = useApp()
</script>

<!-- Every bot is made by a person: where one is needed and there is none, this says so. -->
<div class="flex min-h-53 flex-none flex-col items-center justify-center gap-3.5 rounded-[26px] bg-field p-4 text-center">
  <span class="flex size-16 items-center justify-center rounded-full surface"><Icon name="plus" size={26} /></span>
  <span class="flex flex-col">
    <span class="text-[calc(17px*var(--letters,1))] font-semibold">{t.noBot.title}</span>
    <span class="text-14 text-muted">{t.noBot.note}</span>
  </span>
  {#if !bare && app.participates}<AddLink label={t.createBot} href={newAgentHref()} tall labelled onclick={onfollow} />{/if}
</div>
