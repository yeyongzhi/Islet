<script setup lang="ts">
import { computed } from 'vue'
import { upcomingHolidays, type HolidayInfo } from '@/lib/holidays'
import { upcomingPersonalRest } from '@/lib/holidayPlan'
import { useHolidayPlanStore } from '@/stores/holidayPlan'
import { useIslandStore } from '@/stores/island'
import { Badge } from '@/components/ui/badge'
import { ScrollArea } from '@/components/ui/scroll-area'

const island = useIslandStore()
const holidayPlan = useHolidayPlanStore()
holidayPlan.load()

// 节日按天计算：仅在日期变化时重算
const dayKey = computed(() => `${island.now.getFullYear()}-${island.now.getMonth()}-${island.now.getDate()}`)
const holidays = computed<HolidayInfo[]>(() => {
  const [year, month, day] = dayKey.value.split('-').map(Number)
  return upcomingHolidays(new Date(year, month, day), 5)
})
const personal = computed(() => upcomingPersonalRest(holidayPlan.data ?? [], new Date(island.now.getTime()), 3))

interface Entry { name: string; date: string; days: number; personal: boolean; ongoing?: boolean }
const next = computed<Entry | null>(() => {
  const festival = holidays.value[0]
  const plan = personal.value[0]
  const candidates: Entry[] = []
  if (festival) candidates.push({ name: festival.name, date: festival.date, days: festival.days, personal: false })
  if (plan) candidates.push({ name: plan.name, date: plan.date, days: plan.days, personal: true, ongoing: plan.ongoing })
  return candidates.sort((a, b) => a.date.localeCompare(b.date))[0] ?? null
})
const rest = computed<Entry[]>(() => {
  const festivalEntries: Entry[] = holidays.value.map((item) => ({ name: item.name, date: item.date, days: item.days, personal: false }))
  const planEntries: Entry[] = personal.value.map((item) => ({ name: item.name, date: item.date, days: item.days, personal: true, ongoing: item.ongoing }))
  return [...festivalEntries, ...planEntries]
    .filter((item) => !(next.value && item.name === next.value.name && item.date === next.value.date))
    .sort((a, b) => a.date.localeCompare(b.date))
    .slice(0, 4)
})
const yearRange = computed(() => {
  const year = island.now.getFullYear()
  return `${year}–${year + 1}`
})

const WEEKDAY_TEXT = ['周日', '周一', '周二', '周三', '周四', '周五', '周六'] as const
function weekday(date: string) {
  const [y, m, d] = date.split('-').map(Number)
  return WEEKDAY_TEXT[new Date(y, m - 1, d).getDay()]!
}
function daysText(days: number) {
  return days === 0 ? '就是今天' : `还有 ${days} 天`
}
</script>

<template>
  <div v-if="next" class="flex h-full min-h-0 flex-col justify-center gap-2">
    <div class="flex shrink-0 items-center gap-3">
      <div class="min-w-0">
        <p class="text-xs text-muted-foreground">{{ next.ongoing ? '正在放假' : next.days === 0 ? '今天开始' : '下一个节日' }}</p>
        <p class="flex min-w-0 items-center gap-1.5">
          <span class="truncate text-2xl font-semibold">{{ next.name }}</span>
          <Badge v-if="next.personal" variant="secondary" class="shrink-0 text-[10px]">个人安排</Badge>
        </p>
      </div>
      <div class="ml-auto shrink-0 text-right">
        <p class="text-3xl font-semibold leading-none tabular-nums">{{ next.ongoing || next.days === 0 ? '🎉' : next.days }}</p>
        <p class="mt-1 text-xs text-muted-foreground tabular-nums">{{ next.date }} {{ weekday(next.date) }}</p>
      </div>
    </div>
    <!-- 其余节日与个人安排：空间不足时滚动，不裁切 -->
    <ScrollArea v-if="rest.length" class="min-h-0 border-t border-border pt-2">
      <div class="flex flex-col gap-1 pr-2 text-xs">
        <div v-for="item in rest" :key="`${item.personal ? 'p' : 'f'}${item.name}${item.date}`" class="flex items-center justify-between gap-2">
          <span class="flex min-w-0 items-center gap-1.5">
            <span class="min-w-0 truncate">{{ item.name }}</span>
            <Badge v-if="item.personal" variant="secondary" class="shrink-0 text-[10px]">个人安排</Badge>
          </span>
          <span class="shrink-0 text-muted-foreground tabular-nums">{{ item.date }} · {{ daysText(item.days) }}</span>
        </div>
      </div>
    </ScrollArea>
    <!-- 数据状态：来源与年份明确，节日不等同放假 -->
    <p class="shrink-0 text-xs text-muted-foreground">{{ yearRange }} 年节日按农历与节气本机计算，不等同放假安排；官方年度安排未接入，个人安排可在卡片设置维护</p>
  </div>
  <p v-else class="text-xs text-muted-foreground">节日列表计算中…</p>
</template>
