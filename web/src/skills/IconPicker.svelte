<script lang="ts">
  import type { AgentColor, SkillIcon } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import ColorPicker from '../ui/ColorPicker.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { SKILL_ICONS } from './drafts'

  type Props = { icon: SkillIcon; color: AgentColor }
  let { icon = $bindable(), color = $bindable() }: Props = $props()

  const name = $props.id()
  const options = Object.keys(SKILL_ICONS) as SkillIcon[]
</script>

<!-- What tells the skills apart at a glance. -->
<div class="flex flex-wrap items-center justify-between gap-2">
  <div class="flex flex-wrap gap-1.5" role="radiogroup" aria-label={t.skills.icon}>
    {#each options as option (option)}
      <label class="relative flex">
        <input
          type="radio"
          class="absolute inset-0 z-10 cursor-pointer appearance-none rounded-xl checked:border-2 checked:border-ink"
          {name}
          value={option}
          aria-label={t.skills.icons[option]}
          bind:group={icon}
        />
        <IconTile icon={SKILL_ICONS[option]} tone={option === icon ? color : 'field'} size={44} />
      </label>
    {/each}
  </div>
  <ColorPicker bind:color />
</div>
