<script lang="ts" setup>
import { computed } from 'vue'
import { BriefcaseBusiness, CalendarDays, Coffee, Wallet } from 'lucide-vue-next'
import { useIslandStore } from '@/stores/island'
import { useSettingsStore } from '@/stores/settings'
import { PANEL_OPTIONS } from '@/stores/panels'
import { formatOffworkCountdown } from '@/lib/offworkCountdown'
import { Progress } from '@/components/ui/progress'

const island = useIslandStore()
const settings = useSettingsStore()
const props = defineProps<{ preview?: boolean }>()
// 设置预览使用与预览标题相同的固定时间，不影响真实计时。
const now = computed(() => props.preview ? new Date(2026, 10, 25, 10, 8, 30) : island.now)

const endTime = computed(
  () => settings.getPanelOption('offwork', 'endTime', PANEL_OPTIONS.offwork[0]!.default) as string,
)
const startTime = computed(() => settings.getPanelOption('offwork', 'startTime', '09:00') as string)
const payday = computed(
  () => Number(settings.getPanelOption('offwork', 'payday', PANEL_OPTIONS.offwork[1]!.default) as string),
)
const joinDate = computed(
  () => settings.getPanelOption('offwork', 'joinDate', PANEL_OPTIONS.offwork[2]!.default) as string,
)

const isRestDay = computed(() => {
  const date = now.value
  const day = date.getDay()
  const mode: string = settings.getPanelOption<string>('offwork', 'workMode', 'double')
  if (mode === 'custom') return settings.getPanelOption('offwork', `rest${day}`, day === 0 || day === 6) === true
  if (day === 0) return true
  if (day !== 6) return false
  if (mode === 'single') return false
  if (mode === 'alternate') {
    const monday = Date.UTC(date.getFullYear(), date.getMonth(), date.getDate() - ((day + 6) % 7))
    const weeks = Math.round((monday - Date.UTC(2026, 10, 23)) / 604800000)
    const baseDouble = settings.getPanelOption('offwork', 'alternateBase', 'double') === 'double'
    return (Math.abs(weeks) % 2 === 0) === baseDouble
  }
  return true
})

/** 距下班 */
const offwork = computed(() => formatOffworkCountdown(now.value, endTime.value))
const finished = computed(() => offwork.value.startsWith('已下班'))
const workProgress = computed(() => {
  const toMinutes = (time: string) => { const [h, m] = time.split(':').map(Number); return (h ?? 0) * 60 + (m ?? 0) }
  const start = toMinutes(startTime.value), end = toMinutes(endTime.value)
  if (end <= start) return null
  const current = now.value.getHours() * 60 + now.value.getMinutes() + now.value.getSeconds() / 60
  return Math.max(0, Math.min(100, (current - start) / (end - start) * 100))
})

/** 距发薪日 */
const paydayText = computed(() => {
  const d = now.value
  const today = new Date(d.getFullYear(), d.getMonth(), d.getDate())
  const target = new Date(d.getFullYear(), d.getMonth() + (d.getDate() > payday.value ? 1 : 0), payday.value)
  const days = Math.round((Date.UTC(target.getFullYear(), target.getMonth(), target.getDate()) - Date.UTC(today.getFullYear(), today.getMonth(), today.getDate())) / 86400000)
  return { text: days === 0 ? '今天发工资 🎉' : `${days} 天`, sub: `${target.getMonth() + 1}月${target.getDate()}日` }
})

/** 工龄 */
const tenureText = computed(() => {
  if (!joinDate.value) return null
  const join = new Date(joinDate.value)
  if (Number.isNaN(join.getTime())) return null
  const days = Math.max(0, Math.floor((now.value.getTime() - join.getTime()) / 86400000))
  const years = Math.floor(days / 365)
  return {
    text: years > 0 ? `${years} 年 ${days % 365} 天` : `${days} 天`,
    sub: '已并肩作战',
  }
})
</script>

<template>
  <div class="grid h-full min-h-0 grid-cols-2 gap-3">
    <section class="flex min-h-0 min-w-0 flex-col justify-between">
      <template v-if="isRestDay">
        <p class="flex items-center gap-1.5 text-xs text-muted-foreground"><Coffee class="size-4 shrink-0" />休息日</p>
        <p class="text-lg font-semibold leading-tight">今天好好休息</p>
        <p class="text-xs text-muted-foreground">慢下来，享受自己的时间</p>
      </template>
      <template v-else>
        <div class="flex min-w-0 items-center justify-between gap-1 text-xs text-muted-foreground"><p class="flex min-w-0 items-center gap-1.5"><BriefcaseBusiness class="size-4 shrink-0" />距下班</p><span class="shrink-0 tabular-nums">{{ endTime }}</span></div>
        <div class="flex min-w-0 flex-col gap-1.5 pb-1">
          <p class="text-3xl font-semibold leading-tight tabular-nums">{{ offwork }}</p>
          <p v-if="finished" class="text-xs text-muted-foreground">今天辛苦了，好好休息</p>
          <template v-else-if="workProgress !== null"><Progress :model-value="workProgress" class="h-1.5" aria-label="今日工作进度" /><p class="text-xs text-muted-foreground">今日工作 {{ Math.round(workProgress) }}%</p></template>
        </div>
      </template>
    </section>
    <section class="grid min-h-0 min-w-0 grid-rows-2 gap-2">
      <div class="flex min-h-0 min-w-0 flex-col gap-1">
        <div class="flex min-w-0 items-center justify-between gap-1 text-xs text-muted-foreground">
          <p class="flex min-w-0 items-center gap-1.5"><Wallet class="size-4 shrink-0" /><span class="truncate">距发工资</span></p>
          <span class="shrink-0 tabular-nums">{{ paydayText.sub }}</span>
        </div>
        <p class="truncate text-xl font-semibold leading-tight tabular-nums">{{ paydayText.text }}</p>
      </div>
      <div class="flex min-h-0 min-w-0 flex-col justify-center gap-1 border-t border-border">
        <div class="flex min-w-0 items-center justify-between gap-1 text-xs text-muted-foreground">
          <p class="flex min-w-0 items-center gap-1.5"><CalendarDays class="size-4 shrink-0" /><span>工龄</span></p>
          <span class="shrink-0 tabular-nums">{{ tenureText ? joinDate : '未设置入职日期' }}</span>
        </div>
        <p class="truncate text-lg font-semibold leading-tight tabular-nums">{{ tenureText?.text ?? '—' }}</p>
      </div>
    </section>
  </div>
</template>
