<script lang="ts" setup>
import { computed, onDeactivated, onActivated, ref, watch } from 'vue'
import { Progress } from '@/components/ui/progress'
import TrendLine from '@/components/island/TrendLine.vue'
import { useCompactMetricsStore } from '@/stores/compactMetrics'

interface SystemStats {
  cpu_pct: number
  mem_used_gb: number
  mem_total_gb: number
  mem_pct: number
}

const metrics = useCompactMetricsStore()
const stats = computed<SystemStats | null>(() => metrics.stats)
const failed = computed(() => metrics.statsError)
const cpuHistory = ref<number[]>([])
const memoryHistory = ref<number[]>([])
watch(stats, value => { if (value) { cpuHistory.value = [...cpuHistory.value, value.cpu_pct].slice(-30); memoryHistory.value = [...memoryHistory.value, value.mem_pct].slice(-30) } }, { immediate: true })
onActivated(() => metrics.acquireStats())
onDeactivated(() => metrics.releaseStats())

function usageColor(value: number) {
  if (value > 80) return 'usage-critical'
  if (value > 60) return 'usage-high'
  if (value < 40) return 'usage-low'
  return 'usage-normal'
}
</script>

<template>
  <!-- 系统监控：CPU / 内存 占用 -->
  <div class="grid h-full grid-cols-2 gap-3">
    <div class="min-w-0 gap-0  py-0 ">
      <div class="flex h-full flex-col justify-between gap-1">
        <p class="text-xs text-muted-foreground">CPU</p>
        <p class="text-2xl font-semibold tabular-nums" :class="stats ? usageColor(stats.cpu_pct) : undefined">{{ stats ? `${stats.cpu_pct.toFixed(0)}%` : '—' }}</p>
        <Progress v-if="stats" :model-value="stats.cpu_pct" class="h-2 bg-muted" :class="usageColor(stats.cpu_pct)" aria-label="CPU 使用率" />
        <TrendLine :values="cpuHistory" label="CPU 使用率" />
        <p class="text-xs text-muted-foreground">{{ failed ? (stats ? '更新失败 · 旧数据' : '读取失败') : stats ? '处理器使用率' : '加载中…' }}</p>
      </div>
    </div>
    <div class="min-w-0 gap-0  py-0 ">
      <div class="flex h-full flex-col justify-between gap-1">
        <p class="text-xs text-muted-foreground">内存</p>
        <p class="text-2xl font-semibold tabular-nums" :class="stats ? usageColor(stats.mem_pct) : undefined">{{ stats ? `${stats.mem_pct.toFixed(0)}%` : '—' }}</p>
        <Progress v-if="stats" :model-value="stats.mem_pct" class="h-2 bg-muted" :class="usageColor(stats.mem_pct)" aria-label="内存使用率" />
        <TrendLine :values="memoryHistory" label="内存使用率" />
        <p class="truncate text-xs text-muted-foreground tabular-nums">{{ stats ? `${stats.mem_used_gb} / ${stats.mem_total_gb} GB${failed ? ' · 旧数据' : ''}` : failed ? '读取失败' : '加载中…' }}</p>
      </div>
    </div>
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
