<script setup lang="ts">
import { computed, ref } from 'vue'
import { Card } from '@/components/ui/card'
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { useIslandStore } from '@/stores/island'

const cities = [
  { name: '上海', zone: 'Asia/Shanghai' },
  { name: '东京', zone: 'Asia/Tokyo' },
  { name: '新加坡', zone: 'Asia/Singapore' },
  { name: '迪拜', zone: 'Asia/Dubai' },
  { name: '伦敦', zone: 'Europe/London' },
  { name: '巴黎', zone: 'Europe/Paris' },
  { name: '纽约', zone: 'America/New_York' },
  { name: '洛杉矶', zone: 'America/Los_Angeles' },
  { name: '悉尼', zone: 'Australia/Sydney' },
]
const formatters = new Map(cities.map(({ zone }) => [zone, new Intl.DateTimeFormat('en-GB', {
  timeZone: zone, year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit', hourCycle: 'h23',
})]))
const storageKey = 'islet:world-clock'
const defaults = ['Asia/Shanghai', 'Europe/London', 'America/New_York']
function loadZones(): string[] {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(storageKey) ?? 'null')
    if (Array.isArray(saved) && saved.length === 3 && saved.every(zone => formatters.has(zone))) return saved
  } catch { /* 使用默认城市 */ }
  return defaults
}
const zones = ref(loadZones())
const island = useIslandStore()
const clocks = computed(() => {
  const date = island.now
  const localDay = Date.UTC(date.getFullYear(), date.getMonth(), date.getDate())
  const localMinute = date.getHours() * 60 + date.getMinutes()
  return zones.value.map(zone => {
    const parts = Object.fromEntries(formatters.get(zone)!.formatToParts(date).map(part => [part.type, part.value]))
    const day = Date.UTC(Number(parts.year), Number(parts.month) - 1, Number(parts.day))
    const dayDelta = (day - localDay) / 86_400_000
    const minutes = dayDelta * 1440 + Number(parts.hour) * 60 + Number(parts.minute) - localMinute
    const absolute = Math.abs(minutes)
    const hours = Math.floor(absolute / 60)
    const remainder = absolute % 60
    const offset = minutes === 0 ? '同本地' : `${minutes < 0 ? '−' : '+'}${hours}h${remainder ? ` ${remainder}m` : ''}`
    return { zone, time: `${parts.hour}:${parts.minute}`, day: dayDelta < 0 ? '前一天' : dayDelta > 0 ? '次日' : '今天', offset }
  })
})

function changeZone(index: number, zone: unknown) {
  if (typeof zone !== 'string' || !formatters.has(zone)) return
  const next = zones.value.map((current, slot) => slot === index ? zone : current)
  zones.value = next
  try { localStorage.setItem(storageKey, JSON.stringify(next)) } catch { /* 当前会话仍可切换 */ }
}
</script>

<template>
  <div class="grid min-h-0 grid-cols-3 gap-1.5 py-1">
    <Card v-for="(clock, index) in clocks" :key="index" class="grid min-h-0 min-w-0 grid-rows-[auto_minmax(0,1fr)_auto] gap-1 rounded-lg bg-muted/50 px-1.5 py-2 shadow-none">
      <Select :model-value="clock.zone" @update:model-value="changeZone(index, $event)">
        <SelectTrigger size="compact" class="w-full min-w-0" :aria-label="`第 ${index + 1} 个城市`"><SelectValue /></SelectTrigger>
        <SelectContent><SelectGroup>
          <SelectItem v-for="city in cities" :key="city.zone" :value="city.zone">{{ city.name }}</SelectItem>
        </SelectGroup></SelectContent>
      </Select>
      <time class="self-center text-center text-xl font-semibold leading-none tabular-nums">{{ clock.time }}</time>
      <p class="flex flex-wrap justify-center gap-x-1 text-center text-xs text-muted-foreground" :title="`${clock.day} · 相对本地 ${clock.offset}`">
        <span :class="{ 'text-primary': clock.day !== '今天' }">{{ clock.day }}</span><span>{{ clock.offset }}</span>
      </p>
    </Card>
  </div>
</template>
