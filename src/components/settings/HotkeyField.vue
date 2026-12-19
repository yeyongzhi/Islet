<script setup lang="ts">
import { X } from 'lucide-vue-next'
import { computed, ref } from 'vue'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { captureHotkey, formatHotkey, parseHotkey } from '@/lib/hotkey'

const props = defineProps<{ modelValue: string; label: string }>()
const emit = defineEmits<{ update: [value: string] }>()

const focused = ref(false)
const invalid = ref(false)

const display = computed(() => {
  if (focused.value) return '按下新的快捷键…（Esc 取消）'
  if (invalid.value) return '无效组合，需含 Ctrl / Alt / Win 修饰键'
  return props.modelValue ? formatHotkey(parseHotkey(props.modelValue)) : '未设置'
})

function onKeydown(event: KeyboardEvent) {
  const result = captureHotkey(event)
  if (result === undefined) {
    invalid.value = true
    return
  }
  invalid.value = false
  focused.value = false
  ;(event.target as HTMLElement).blur()
  if (result) emit('update', formatHotkey(result))
}

function clear() {
  invalid.value = false
  emit('update', '')
}
</script>

<template>
  <div class="flex items-center gap-1.5">
    <span class="min-w-0 flex-1 truncate text-sm">{{ label }}</span>
    <Input
      readonly
      class="h-7 w-44 cursor-default text-center text-xs"
      :model-value="display"
      :aria-label="`${label}快捷键，聚焦后按下新组合键`"
      @focus="() => { focused = true; invalid = false }"
      @blur="focused = false"
      @keydown="onKeydown"
    />
    <Button v-if="modelValue" variant="ghost" size="icon" class="size-7 shrink-0" :aria-label="`清除${label}快捷键`" @click="clear"><X class="size-3.5" /></Button>
    <span v-else class="w-7 shrink-0" aria-hidden="true" />
  </div>
</template>
