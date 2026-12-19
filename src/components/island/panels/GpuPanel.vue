<script setup lang="ts">
import { computed, onActivated, onBeforeUnmount, onMounted, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { RefreshCw } from 'lucide-vue-next'
import TrendLine from '@/components/island/TrendLine.vue'
import { Progress } from '@/components/ui/progress'
import { Button } from '@/components/ui/button'

interface GpuInfo {
  name: string
  utilization_pct: number
  memory_used_mb: number
  memory_total_mb: number
  temperature_c: number
}

const info = ref<GpuInfo | null>(null)
const gpuCount = ref(0)
const error = ref('')
const usageHistory = ref<number[]>([])
/** 最后一次成功读取的时间（保留旧数据时据此标注已过时） */
const lastSuccessAt = ref(0)
let timer: number | undefined
let busy = false
let tickCount = 0

async function refresh() {
  if (busy || document.hidden) return
  busy = true
  try {
    const gpus = await invoke<GpuInfo[]>('get_gpu_info')
    gpuCount.value = gpus.length
    info.value = gpus[0] ?? null
    error.value = ''
    lastSuccessAt.value = Date.now()
    if (info.value) usageHistory.value = [...usageHistory.value, info.value.utilization_pct].slice(-30)
  } catch (e) {
    error.value = e instanceof Error ? e.message : String(e)
  } finally {
    busy = false
  }
}

function tick() {
  // 读取失败时退避：每 6 个 tick 才重试一次（nvidia-smi 是子进程调用）
  tickCount++
  if (error.value && tickCount % 6 !== 0) return
  void refresh()
}

onMounted(() => {
  void refresh()
  timer = window.setInterval(tick, 5000)
})
onActivated(() => void refresh())
onBeforeUnmount(() => window.clearInterval(timer))

const memoryText = computed(() => {
  if (!info.value) return '—'
  return `${(info.value.memory_used_mb / 1024).toFixed(1)} / ${(info.value.memory_total_mb / 1024).toFixed(1)} GB`
})
const memoryPct = computed(() => {
  if (!info.value?.memory_total_mb) return 0
  return Math.min(100, Math.round(info.value.memory_used_mb / info.value.memory_total_mb * 100))
})
function usageColor(value: number) {
  if (value > 80) return 'usage-critical'
  if (value > 60) return 'usage-high'
  if (value < 40) return 'usage-low'
  return 'usage-normal'
}
function tempColor(value: number) {
  if (value >= 80) return 'text-red-500'
  if (value >= 70) return 'text-orange-500'
  return 'text-muted-foreground'
}
const staleText = computed(() => lastSuccessAt.value
  ? `已过时 · 最后成功 ${new Date(lastSuccessAt.value).toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit' })}`
  : '')
</script>

<template>
  <div v-if="info" class="flex h-full min-h-0 flex-col justify-center gap-1.5">
    <p class="truncate text-xs text-muted-foreground" :title="info.name">{{ info.name }}<span v-if="gpuCount > 1"> · 共 {{ gpuCount }} 块，显示第 1 块</span></p>
    <div class="flex items-baseline gap-2">
      <p class="text-2xl font-semibold tabular-nums" :class="usageColor(info.utilization_pct)">{{ info.utilization_pct }}%</p>
      <span class="text-xs text-muted-foreground">GPU 占用</span>
      <span class="ml-auto text-xs tabular-nums" :class="tempColor(info.temperature_c)">{{ info.temperature_c }}°C</span>
    </div>
    <Progress :model-value="info.utilization_pct" class="h-2 bg-muted" :class="usageColor(info.utilization_pct)" aria-label="GPU 使用率" />
    <TrendLine :values="usageHistory" label="GPU 使用率" />
    <p class="text-xs text-muted-foreground tabular-nums">显存 {{ memoryText }}</p>
    <Progress :model-value="memoryPct" class="h-1.5 bg-muted" :class="usageColor(memoryPct)" aria-label="显存占用" />
    <!-- 刷新失败但保留旧数据：注明已过时与最后成功时间，提供重试 -->
    <div v-if="error" class="flex items-center justify-between gap-2 text-xs" role="status">
      <span class="min-w-0 truncate text-destructive" :title="error">更新失败{{ staleText ? ` · ${staleText}` : '' }}</span>
      <Button variant="ghost" size="sm" class="h-6 shrink-0 text-xs" :disabled="busy" @click="void refresh()"><RefreshCw class="size-3.5" />重试</Button>
    </div>
  </div>
  <div v-else class="flex h-full min-h-0 flex-col items-center justify-center gap-2 text-center">
    <p class="text-xs text-muted-foreground">{{ busy && !error ? '读取显卡信息中…' : error || '读取显卡信息中…' }}</p>
    <p v-if="error" class="text-xs text-muted-foreground">本面板通过 nvidia-smi 读取，仅支持 NVIDIA 显卡</p>
    <Button v-if="error" variant="ghost" size="sm" class="h-7 text-xs" aria-label="重新检测显卡" @click="error = ''; void refresh()"><RefreshCw class="size-3.5" />重新检测</Button>
  </div>
</template>

<style scoped>
.usage-low { color: #15803d; --usage-color: #22c55e; }
.usage-normal { color: var(--foreground); --usage-color: var(--primary); }
.usage-high { color: #c2410c; --usage-color: #f97316; }
.usage-critical { color: #dc2626; --usage-color: #ef4444; }
:global(.dark) .usage-low { color: #4ade80; }
:global(.dark) .usage-high { color: #fb923c; }
:global(.dark) .usage-critical { color: #f87171; }
:deep([data-slot='progress-indicator']) { background-color: var(--usage-color, var(--primary)); }
p[class*='usage-'] { transition: color 250ms ease; }
@media (prefers-reduced-motion: reduce) {
  p[class*='usage-'], :deep([data-slot='progress-indicator']) { transition: none; }
}
</style>
