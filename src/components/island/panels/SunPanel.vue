<script setup lang="ts">
import { RefreshCw, Sunrise, Sunset } from 'lucide-vue-next'
import { computed, onActivated, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import sunIllustration from '@/assets/panel-illustrations/sun.png'
import { Button } from '@/components/ui/button'
import { Progress } from '@/components/ui/progress'
import { fetchSunTimes, type SunTimesBundle } from '@/services/openMeteo'
import { useIslandStore } from '@/stores/island'
import { useSettingsStore } from '@/stores/settings'

const island = useIslandStore()
const settings = useSettingsStore()

const data = ref<SunTimesBundle | null>(null)
/** idle 未配置 | loading 首次加载 | ready 成功 | error 失败（可能仍保留旧数据） */
const status = ref<'idle' | 'loading' | 'ready' | 'error'>('idle')
const errorMessage = ref('')
const updatedAt = ref(0)
let requestSeq = 0
let timer: number | undefined

const locationReady = computed(() => !!settings.prefs.weatherLocation || !!settings.prefs.weatherCity.trim())
const dayKey = computed(() => `${island.now.getFullYear()}-${island.now.getMonth()}-${island.now.getDate()}`)

/** 请求身份：仅最新请求可写入数据，防止旧响应覆盖新数据 */
async function load(force = false) {
  if (!locationReady.value) { status.value = 'idle'; return }
  if (!force && data.value && updatedAt.value && Date.now() - updatedAt.value < 30 * 60000) return
  const id = ++requestSeq
  status.value = 'loading'
  try {
    const result = await fetchSunTimes(settings.prefs.weatherCity, settings.prefs.weatherLocation)
    if (id !== requestSeq) return
    data.value = result
    status.value = 'ready'
    errorMessage.value = ''
    updatedAt.value = Date.now()
  } catch (e) {
    if (id !== requestSeq) return
    status.value = 'error'
    errorMessage.value = e instanceof Error ? e.message : '日出日落获取失败'
  }
}

onMounted(() => {
  void load(true)
  timer = window.setInterval(() => void load(), 30 * 60000)
})
onActivated(() => void load())
onBeforeUnmount(() => window.clearInterval(timer))
// 换城市或跨天时立即刷新；旧响应由请求身份丢弃
watch([locationReady, () => settings.prefs.weatherCity, () => settings.prefs.weatherLocation, dayKey], () => void load(true))

const todayKey = computed(() => {
  const d = island.now
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`
})
/** 旧数据：数据日期不是今天（刷新失败时保留旧数据并标明所属日期） */
const isStale = computed(() => !!data.value && data.value.date !== todayKey.value)
const updatedText = computed(() => updatedAt.value
  ? `更新于 ${new Date(updatedAt.value).toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit' })}`
  : '')

const toMinutes = (time: string) => {
  const [h, m] = time.split(':').map(Number)
  return (h || 0) * 60 + (m || 0)
}
const nowMinutes = computed(() => island.now.getHours() * 60 + island.now.getMinutes() + island.now.getSeconds() / 60)
const sunriseMin = computed(() => data.value ? toMinutes(data.value.sunrise) : 0)
const sunsetMin = computed(() => data.value ? toMinutes(data.value.sunset) : 0)
const phase = computed<'before' | 'day' | 'after' | null>(() => {
  if (!data.value) return null
  if (nowMinutes.value < sunriseMin.value) return 'before'
  if (nowMinutes.value > sunsetMin.value) return 'after'
  return 'day'
})
const progress = computed(() => {
  if (!data.value || phase.value === null) return 0
  const span = Math.max(1, sunsetMin.value - sunriseMin.value)
  return Math.min(100, Math.max(0, ((nowMinutes.value - sunriseMin.value) / span) * 100))
})
const daylightText = computed(() => {
  if (!data.value) return ''
  const hours = Math.floor(data.value.daylightSec / 3600)
  const minutes = Math.round((data.value.daylightSec % 3600) / 60)
  return `昼长 ${hours} 小时 ${minutes} 分`
})
function durationText(minutes: number): string {
  const hours = Math.floor(minutes / 60)
  const rest = Math.round(minutes % 60)
  return hours ? `${hours} 小时 ${rest} 分` : `${rest} 分钟`
}
const phaseText = computed(() => {
  if (!data.value || phase.value === null) return ''
  if (phase.value === 'before') return `距日出 ${durationText(sunriseMin.value - nowMinutes.value)}`
  if (phase.value === 'after') return '已入夜，明天见'
  return `距日落 ${durationText(sunsetMin.value - nowMinutes.value)}`
})
</script>

<template>
  <div class="flex h-full min-h-0 flex-col justify-center gap-3">
    <div class="flex items-center justify-between gap-2 text-xs">
      <span class="flex items-center gap-1.5"><Sunrise class="size-4 shrink-0 text-primary" aria-hidden="true" />日出 <span class="font-semibold tabular-nums">{{ data?.sunrise ?? '--:--' }}</span></span>
      <!-- 展示插画：正文仍以时间与进度为主体 -->
      <img :src="sunIllustration" class="h-10 w-auto max-w-[30%] shrink object-contain" alt="" aria-hidden="true" />
      <span class="flex items-center gap-1.5">日落 <span class="font-semibold tabular-nums">{{ data?.sunset ?? '--:--' }}</span><Sunset class="size-4 shrink-0 text-primary" aria-hidden="true" /></span>
    </div>
    <!-- 昼长进度：填充为已过白昼比例，光标点为当前时刻 -->
    <div class="relative">
      <Progress :model-value="progress" class="h-2 bg-muted" :aria-label="`昼长进度 ${Math.round(progress)}%`" />
      <span
        v-if="data"
        class="absolute top-1/2 size-3 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 border-background bg-primary transition-[left] duration-500"
        :style="{ left: `${progress}%` }"
        aria-hidden="true"
      />
    </div>
    <div class="flex items-center justify-between gap-2 text-xs">
      <span class="text-muted-foreground">{{ phaseText || '—' }}</span>
      <span v-if="data" class="min-w-0 truncate text-muted-foreground tabular-nums" :title="daylightText">{{ daylightText }}</span>
    </div>
    <!-- 数据来源与状态行：城市、日期、更新时间、旧数据与失败提示 -->
    <div v-if="data" class="flex items-center justify-between gap-2 text-xs">
      <span class="min-w-0 truncate text-muted-foreground" :title="`${data.city} · ${data.date}${isStale ? '（旧数据）' : ''}`">
        {{ data.city }} · {{ data.date }}<span v-if="isStale"> · 旧数据</span>
      </span>
      <span class="flex shrink-0 items-center gap-1.5">
        <span v-if="status === 'error'" class="text-destructive" role="status">更新失败</span>
        <span v-else-if="updatedText" class="text-muted-foreground tabular-nums">{{ updatedText }}</span>
        <Button variant="ghost" size="icon" class="size-6 hover:bg-accent" aria-label="刷新日出日落" :disabled="status === 'loading'" @click="load(true)">
          <RefreshCw class="size-4" aria-hidden="true" />
        </Button>
      </span>
    </div>
    <p v-if="status === 'error'" class="text-xs text-muted-foreground" role="status">{{ errorMessage }}</p>
    <!-- 未配置 / 首次加载 / 失败且无旧数据：固定占位，不伪造时间或进度 -->
    <p v-if="!locationReady" class="text-xs text-muted-foreground">请先在设置中配置天气城市</p>
    <p v-else-if="status === 'loading' && !data" class="text-xs text-muted-foreground" role="status">加载中…</p>
    <p v-else-if="status === 'error' && !data" class="text-xs text-muted-foreground">日出日落获取失败，稍后自动重试</p>
  </div>
</template>
