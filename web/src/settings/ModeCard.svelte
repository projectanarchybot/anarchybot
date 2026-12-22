<script lang="ts">
  import ModeSwitch from './ModeSwitch.svelte'
  import SettingsCard from './SettingsCard.svelte'

  let { wanted }: { wanted: boolean } = $props()
</script>

<SettingsCard group="assistente" {wanted}>
  <ModeSwitch />
</SettingsCard>
