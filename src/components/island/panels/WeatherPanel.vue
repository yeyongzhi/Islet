<script lang="ts" setup>
import { RefreshCw, Wind, Droplets, CloudRain, AirVent } from 'lucide-vue-next'
import { onMounted } from 'vue'
import PanelDetailIcon from '@/components/island/PanelDetailIcon.vue'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { ScrollArea } from '@/components/ui/scroll-area'
import { weatherIcon, weatherText } from '@/services/openMeteo'
import { useWeatherStore } from '@/stores/weather'

const weather = useWeatherStore()
onMounted(() => { void weather.load() })

const WEEKDAY = ['周日', '周一', '周二', '周三', '周四', '周五', '周六'] as const

function airLabel(value: number | null | undefined) {
  if (value == null) return '暂无数据'
  if (value <= 20) return '优'
  if (value <= 40) return '良'
  if (value <= 60) return '一般'
  if (value <= 80) return '较差'
  if (value <= 100) return '很差'
  return '极差'
}

function dateLabel(date: string, index: number) {
  if (index === 0) return '今天'
  const d = new Date(`${date}T00:00:00`)
  return WEEKDAY[d.getDay()]
}

</script>

<template>
  <!-- 天气面板：今日详情 + 未来几天预报（城市在设置窗口配置） -->
  <div class="flex h-full flex-col gap-2">

    <!-- 加载中 -->
    <div v-if="weather.status === 'loading' && !weather.data" class="flex flex-1 items-center justify-center text-xs text-muted-foreground" role="status">加载中…</div>

    <!-- 加载失败 -->
    <Alert v-else-if="weather.status === 'error' && !weather.data">
      <AlertTitle>天气加载失败</AlertTitle>
      <AlertDescription>{{ weather.errorMessage }}</AlertDescription>
      <Button size="sm" class="mt-2 w-fit" @click="weather.load()"
        >重试</Button
      >
    </Alert>

    <!-- 数据就绪 -->
    <div v-else-if="weather.data" class="flex min-h-0 flex-1 gap-3">
      <!-- 左：当前天气与实时详情 -->
      <div class="relative w-[46%] min-w-0 shrink-0">
        <Button variant="ghost" size="icon" class="absolute right-2 top-0 z-10 size-7" aria-label="刷新天气" :disabled="weather.status === 'loading'" @click="weather.load(true)"><RefreshCw /></Button>
        <ScrollArea class="weather-details h-full">
          <div class="flex min-h-full flex-col gap-1">
            <div class="flex items-center gap-2 pr-7">
              <PanelDetailIcon :name="weatherIcon(weather.data.current.weatherCode)" class="size-14 shrink-0" />
              <div class="flex min-w-0 flex-col gap-1">
                <p class="text-4xl font-semibold leading-none tabular-nums">{{ weather.data.current.temperature }}°</p>
                <p class="whitespace-nowrap text-xs text-muted-foreground tabular-nums">{{ weather.data.daily[0] ? `${weather.data.daily[0].min}° ~ ${weather.data.daily[0].max}°` : '暂无温度范围' }}</p>
              </div>
            </div>
            <div class="mt-1 flex min-w-0 items-center justify-between gap-1 text-xs text-muted-foreground">
              <p class="min-w-0 truncate" :title="`${weatherText(weather.data.current.weatherCode)} · ${weather.data.city}`">{{ weatherText(weather.data.current.weatherCode) }} · {{ weather.data.city }}<span v-if="weather.showingOldCity"> · 上次城市</span><span v-else-if="weather.status === 'error'"> · 旧数据</span></p>
              <p v-if="weather.status === 'error'" class="shrink-0 whitespace-nowrap" role="status" :title="weather.errorMessage">更新失败</p>
              <p v-else-if="weather.updatedAt" class="shrink-0 whitespace-nowrap tabular-nums" :title="`更新时间：${new Date(weather.updatedAt).toLocaleString('zh-CN')}`">更新于 {{ new Date(weather.updatedAt).toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit' }) }}</p>
            </div>
            <p v-if="weather.showingOldCity" class="text-xs text-muted-foreground" role="status">{{ weather.status === 'loading' ? `正在查询 ${weather.requestedCity}` : `${weather.requestedCity} 查询失败` }}</p>
            <div class="mt-auto grid grid-cols-2 gap-x-1 gap-y-1 rounded-md bg-muted/50 px-1.5 py-1.5 text-xs">
              <p class="flex min-w-0 items-center gap-1 text-muted-foreground"><Wind class="size-4 shrink-0" /><span class="sr-only">风速</span><span class="whitespace-nowrap text-foreground tabular-nums">{{ weather.data.current.windSpeed == null ? '—' : `${weather.data.current.windSpeed.toFixed(1)} m/s` }}</span></p>
              <p class="flex min-w-0 items-center gap-1 text-muted-foreground"><Droplets class="size-4 shrink-0" /><span class="sr-only">湿度</span><span class="whitespace-nowrap text-foreground tabular-nums">{{ weather.data.current.humidity == null ? '—' : `${Math.round(weather.data.current.humidity)}%` }}</span></p>
              <p class="flex min-w-0 items-center gap-1 text-muted-foreground"><CloudRain class="size-4 shrink-0" /><span class="sr-only">当前时段降水量</span><span class="whitespace-nowrap text-foreground tabular-nums">{{ weather.data.current.precipitation == null ? '—' : `${weather.data.current.precipitation} mm` }}</span></p>
              <p class="flex min-w-0 items-center gap-1 text-muted-foreground"><AirVent class="size-4 shrink-0" /><span class="sr-only">欧洲空气质量指数</span><span class="whitespace-nowrap text-foreground">{{ airLabel(weather.data.airQuality?.europeanAqi) }}</span></p>
            </div>
          </div>
        </ScrollArea>
      </div>

      <!-- 右：未来几天（列表超出高度时滚动） -->
      <ScrollArea class="min-w-0 flex-1">
        <p class="mb-1.5 text-xs font-medium text-muted-foreground">未来天气 <span class="font-normal">· 今日降水概率 {{ weather.data.daily[0]?.precipitationProbability == null ? '—' : `${Math.round(weather.data.daily[0].precipitationProbability)}%` }}</span></p>
        <div class="flex flex-col gap-0.5">
          <div
            v-for="(day, i) in weather.data.daily"
            :key="day.date"
            class="flex items-center justify-between rounded-md px-1.5 py-1"
          >
            <span class="w-10 shrink-0 text-sm">{{ dateLabel(day.date, i) }}</span>
            <span class="flex min-w-0 flex-1 items-center gap-1.5 text-sm text-muted-foreground">
              <PanelDetailIcon :name="weatherIcon(day.weatherCode)" />
              <span class="truncate">{{ weatherText(day.weatherCode) }}</span>
            </span>
            <span class="shrink-0 text-sm tabular-nums">
              <span class="font-medium">{{ day.max }}°</span>
              <span class="ml-1 text-muted-foreground">{{ day.min }}°</span>
            </span>
          </div>
        </div>
      </ScrollArea>
    </div>
  </div>
</template>

<style scoped>
.weather-details :deep([data-slot="scroll-area-viewport"] > div) {
  height: 100%;
  min-height: 100%;
}
</style>
