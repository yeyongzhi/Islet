<script setup lang="ts">
import { computed } from 'vue'
import { panelIllustration } from '@/lib/panelIllustrations'
import { PANELS, type PanelId } from '@/stores/panels'
const props = defineProps<{ id: PanelId }>()
const image = computed(() => panelIllustration(props.id))
const icon = computed(() => PANELS.find(panel => panel.id === props.id)?.icon)
</script>

<template>
  <img v-if="image" :src="image" alt="" aria-hidden="true" />
  <component :is="icon" v-else aria-hidden="true" />
</template>
