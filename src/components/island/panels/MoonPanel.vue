<script setup lang="ts">
import { computed } from 'vue'
import { moonPhase } from '@/lib/moonPhase'
import { useIslandStore } from '@/stores/island'

const island = useIslandStore()
// 纯数学计算开销极小，随每秒时钟更新也无妨
const info = computed(() => moonPhase(island.now))

const RADIUS = 28
// 固定配色在亮暗两种主题下都可读：月面暖白、阴影深灰
const MOON_LIGHT = '#efe9db'
const MOON_DARK = '#333743'

/** 暗半圆路径：上半月（盈）亮面在右，暗面画左半圆；下半月反之 */
const halfPath = computed(() => {
  const start = 'M32 4'
  const arc = info.value.waxing ? 'A28 28 0 0 0 32 60' : 'A28 28 0 0 1 32 60'
  return `${start} ${arc} Z`
})
const ellipseRx = computed(() => RADIUS * Math.abs(info.value.terminator))
</script>

<template>
  <div class="flex h-full min-h-0 items-center gap-4">
    <!-- 图形随容器高度放大，受父级 min-h-0 约束不溢出 -->
    <div class="flex h-full min-h-0 min-w-0 items-center justify-center overflow-hidden">
      <svg viewBox="0 0 64 64" class="aspect-square h-full max-h-28 w-auto" role="img" :aria-label="`当前月相：${info.name}，照亮 ${Math.round(info.illumination * 100)}%`">
      <circle cx="32" cy="32" :r="RADIUS" :fill="MOON_LIGHT" />
      <path :d="halfPath" :fill="MOON_DARK" />
      <ellipse cx="32" cy="32" :rx="ellipseRx" ry="28" :fill="info.terminator > 0 ? MOON_DARK : MOON_LIGHT" />
      <circle cx="32" cy="32" :r="RADIUS" fill="none" stroke="rgb(0 0 0 / 12%)" stroke-width="1" />
    </svg>
    </div>
    <div class="flex min-w-0 flex-col gap-1">
      <p class="text-2xl font-semibold leading-none">{{ info.name }}</p>
      <p class="text-xs text-muted-foreground tabular-nums">月龄 {{ info.ageDays.toFixed(1) }} 天 · 照亮 {{ Math.round(info.illumination * 100) }}%</p>
      <p class="mt-1 text-xs tabular-nums">下次满月 <span class="font-semibold">{{ info.daysToFull.toFixed(1) }}</span> 天</p>
      <p class="text-xs tabular-nums">下次新月 <span class="font-semibold">{{ info.daysToNew.toFixed(1) }}</span> 天</p>
    </div>
  </div>
</template>
