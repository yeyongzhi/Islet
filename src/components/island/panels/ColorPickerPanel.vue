<script setup lang="ts">
import { Copy, Pipette } from 'lucide-vue-next'
import { computed, inject, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { toast } from 'vue-sonner'
import { Button } from '@/components/ui/button'
import { panelCollapseKey } from '@/lib/panelCollapse'

const collapse = inject(panelCollapseKey, () => {})

const picking = ref(false)
const current = ref<string | null>(null)
const history = ref<string[]>([])

function hexToRgb(hex: string) {
  const value = Number.parseInt(hex.slice(1), 16)
  return { r: (value >> 16) & 255, g: (value >> 8) & 255, b: value & 255 }
}
const rgbText = computed(() => {
  if (!current.value) return ''
  const { r, g, b } = hexToRgb(current.value)
  return `rgb(${r}, ${g}, ${b})`
})
const hslText = computed(() => {
  if (!current.value) return ''
  const { r, g, b } = hexToRgb(current.value)
  const rn = r / 255, gn = g / 255, bn = b / 255
  const max = Math.max(rn, gn, bn), min = Math.min(rn, gn, bn)
  const l = (max + min) / 2
  let h = 0, s = 0
  if (max !== min) {
    const d = max - min
    s = l > 0.5 ? d / (2 - max - min) : d / (max + min)
    if (max === rn) h = ((gn - bn) / d + (gn < bn ? 6 : 0)) / 6
    else if (max === gn) h = ((bn - rn) / d + 2) / 6
    else h = ((rn - gn) / d + 4) / 6
  }
  return `hsl(${Math.round(h * 360)}, ${Math.round(s * 100)}%, ${Math.round(l * 100)}%)`
})

/** 开始取色：先收起灵动岛让位，再进入全局拾取（单击取色 / Esc 取消） */
async function startPick() {
  if (picking.value) return
  picking.value = true
  collapse()
  try {
    const hex = await invoke<string | null>('pick_screen_color')
    if (hex) {
      current.value = hex
      history.value = [hex, ...history.value.filter(item => item !== hex)].slice(0, 8)
    }
  } catch {
    toast.error('取色失败，请重试')
  } finally {
    picking.value = false
  }
}

async function copy(text: string) {
  try {
    await invoke('write_clipboard', { text })
    toast.success(`已复制 ${text}`)
  } catch {
    toast.error('复制失败')
  }
}
</script>

<template>
  <div class="flex h-full min-h-0 flex-col justify-center gap-2">
    <div class="flex items-center gap-2.5">
      <div class="size-12 shrink-0 rounded-lg border border-border" :style="{ background: current ?? 'transparent' }" aria-hidden="true" />
      <div class="min-w-0 flex-1">
        <p class="text-xl font-semibold tabular-nums">{{ current ?? '—' }}</p>
        <p v-if="current" class="truncate text-xs text-muted-foreground tabular-nums">{{ rgbText }} · {{ hslText }}</p>
        <p v-else class="text-xs text-muted-foreground">在屏幕任意位置单击拾取颜色</p>
      </div>
      <Button v-if="current" variant="ghost" size="icon" class="ml-auto shrink-0" :aria-label="`复制 ${current}`" @click="copy(current)"><Copy class="size-4" /></Button>
    </div>
    <Button class="h-8" :disabled="picking" @click="startPick">
      <Pipette class="size-4" />{{ picking ? '取色中…（Esc 取消）' : '开始取色' }}
    </Button>
    <div v-if="history.length" class="flex items-center gap-1.5">
      <span class="shrink-0 text-xs text-muted-foreground">最近</span>
      <Button
        v-for="item in history"
        :key="item"
        variant="ghost"
        size="icon"
        class="size-6 shrink-0 rounded-md border border-border p-0"
        :style="{ background: item }"
        :title="item"
        :aria-label="`复制颜色 ${item}`"
        @click="copy(item)"
      />
    </div>
  </div>
</template>
