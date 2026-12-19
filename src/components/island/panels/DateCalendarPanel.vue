<script setup lang="ts">
import { computed, shallowRef, watch } from 'vue'
import { CalendarDate, getLocalTimeZone, today, type DateValue } from '@internationalized/date'
import { Solar } from 'lunar-typescript'
import { Calendar } from '@/components/ui/calendar'
import { useIslandStore } from '@/stores/island'

const island = useIslandStore()
const currentDay = computed(() => new CalendarDate(island.now.getFullYear(), island.now.getMonth() + 1, island.now.getDate()))
const selected = shallowRef<DateValue>(today(getLocalTimeZone()))
const month = shallowRef<DateValue>(selected.value)
watch(() => currentDay.value.toString(), (_next, previous) => {
  if (previous && selected.value.toString() === previous) {
    selected.value = currentDay.value
    month.value = currentDay.value
  }
})

const details = computed(() => {
  const date = selected.value
  const utc = new Date(Date.UTC(date.year, date.month - 1, date.day))
  const dayOfYear = Math.floor((utc.getTime() - Date.UTC(date.year, 0, 1)) / 86400000) + 1
  const thursday = new Date(utc)
  thursday.setUTCDate(thursday.getUTCDate() + 4 - (thursday.getUTCDay() || 7))
  const week = Math.ceil(((thursday.getTime() - Date.UTC(thursday.getUTCFullYear(), 0, 1)) / 86400000 + 1) / 7)
  const lunar = Solar.fromYmd(date.year, date.month, date.day).getLunar()
  // 参考设计用「十一月」而非传统「冬月」。
  const lunarMonth = lunar.getMonthInChinese() === '冬' ? '十一' : lunar.getMonthInChinese()
  return { dayOfYear, week, lunar: `${lunarMonth}月${lunar.getDayInChinese()}`, weekday: `周${'日一二三四五六'[utc.getUTCDay()]}` }
})
function isWeekend(date: DateValue) {
  const day = new Date(Date.UTC(date.year, date.month - 1, date.day)).getUTCDay()
  return day === 0 || day === 6
}
/** 相邻月份的周末：参考设计中以浅红展示（如上月 29 日） */
function isOutside(date: DateValue) {
  return date.month !== month.value.month || date.year !== month.value.year
}
</script>

<template>
  <div class="date-calendar flex h-full min-h-0 min-w-0 items-stretch gap-3">
    <!-- 左侧：日期进度（左对齐） -->
    <div class="flex w-[38%] min-w-0 shrink-0 flex-col justify-center gap-1 text-left">
      <p class="whitespace-nowrap text-base font-normal leading-5 tabular-nums">{{ selected.year }}年{{ selected.month }}月</p>
      <p class="text-center text-[60px] font-semibold leading-none tabular-nums">{{ selected.day }}</p>
      <p class="flex gap-1 whitespace-nowrap text-xs leading-4 text-muted-foreground tabular-nums">
        <span>第{{ details.dayOfYear }}天</span>
        <span>第{{ details.week }}周</span>
      </p>
      <p class="whitespace-nowrap text-sm leading-5">农历{{ details.lunar }} {{ details.weekday }}</p>
    </div>
    <!-- 右侧：纯月历网格（无导航，6 周全显；点选相邻月份可翻月） -->
    <Calendar
      v-model="selected"
      v-model:placeholder="month"
      class="date-calendar-grid min-w-0 flex-1 p-0"
      locale="zh-CN"
      :week-starts-on="0"
      fixed-weeks
      hide-navigation-tooltip
    >
      <template #day="{ date }">
        <span :class="isWeekend(date) ? (isOutside(date) ? 'is-outside-weekend' : 'text-red-500') : ''">{{ date.day }}</span>
      </template>
    </Calendar>
  </div>
</template>

<style scoped>
/* 隐藏导航栏，仅保留月历网格（参考设计无导航区）；网格整体在剩余高度内垂直居中。 */
.date-calendar :deep(.date-calendar-grid) { display: flex; min-height: 0; flex-direction: column; justify-content: center; }
.date-calendar :deep(.date-calendar-grid [data-slot="calendar-header"]) { display: none; }
.date-calendar :deep(.date-calendar-grid [data-slot="calendar-header"] + div) { margin-top: 0; }
.date-calendar :deep(.date-calendar-grid [data-slot="calendar-grid"]) { width: 100%; }
.date-calendar :deep(.date-calendar-grid [data-slot="calendar-grid-row"]) { height: 20px; margin-top: 0; align-items: center; justify-content: space-between; }
.date-calendar :deep(.date-calendar-grid [data-slot="calendar-head-cell"]) { flex: 1; height: 16px; font-size: .6875rem; line-height: 16px; font-weight: 400; }
/* 表头周日与周六为红色。 */
.date-calendar :deep(.date-calendar-grid [data-slot="calendar-head-cell"]:first-child),
.date-calendar :deep(.date-calendar-grid [data-slot="calendar-head-cell"]:last-child) { color: #ef4444; }
.date-calendar :deep(.date-calendar-grid [data-slot="calendar-cell"]) { display: flex; flex: 1; height: 20px; min-height: 0; align-items: center; justify-content: center; padding: 0; }
.date-calendar :deep(.date-calendar-grid [data-slot="calendar-cell-trigger"]) { width: 18px; height: 18px; min-height: 0; padding: 0; border-radius: 9999px; font-size: .6875rem; line-height: 1; }
/* 相邻月份：工作日浅灰、周末浅红（如上月 29）。 */
.date-calendar :deep(.date-calendar-grid [data-slot="calendar-cell-trigger"][data-outside-view] span) { color: #c0c4cb; }
.date-calendar :deep(.date-calendar-grid [data-slot="calendar-cell-trigger"][data-outside-view] span.is-outside-weekend) { color: #fca5a5; }
/* 今天与选中日：红色实心圆白字。 */
.date-calendar :deep(.date-calendar-grid [data-slot="calendar-cell-trigger"][data-selected]) { background: #ef4444; color: #fff; opacity: 1; }
.date-calendar :deep(.date-calendar-grid [data-slot="calendar-cell-trigger"][data-selected] span) { color: inherit; }
.date-calendar :deep(.date-calendar-grid [data-slot="calendar-cell-trigger"][data-today]:not([data-selected])),
.date-calendar :deep(.date-calendar-grid [data-slot="calendar-cell-trigger"][data-today]:not([data-selected]) span) { color: #ef4444; }
</style>
