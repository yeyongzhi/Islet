<script setup lang="ts">
import { computed, onActivated, onDeactivated, onUnmounted, ref } from 'vue'
import { Button } from '@/components/ui/button'
import { Card } from '@/components/ui/card'
import { ScrollArea } from '@/components/ui/scroll-area'

const elapsed = ref(0)
const startedAt = ref<number | null>(null)
const laps = ref<number[]>([])
const running = computed(() => startedAt.value !== null)
let accumulated = 0
let interval: number | undefined

function tick() {
  elapsed.value = accumulated + (startedAt.value === null ? 0 : performance.now() - startedAt.value)
}

function stopRefresh() {
  window.clearInterval(interval)
  interval = undefined
}

function startRefresh() {
  if (!running.value || interval !== undefined) return
  tick()
  interval = window.setInterval(tick, 33)
}

function toggle() {
  if (startedAt.value === null) {
    startedAt.value = performance.now()
    startRefresh()
  } else {
    tick()
    accumulated = elapsed.value
    startedAt.value = null
    stopRefresh()
  }
}

function reset() {
  stopRefresh()
  startedAt.value = null
  accumulated = 0
  elapsed.value = 0
  laps.value = []
}

function lap() {
  tick()
  laps.value.push(elapsed.value)
}

function format(milliseconds: number) {
  const centiseconds = Math.floor(milliseconds / 10)
  const minutes = Math.floor(centiseconds / 6000)
  const seconds = Math.floor(centiseconds / 100) % 60
  return `${String(minutes).padStart(2, '0')}:${String(seconds).padStart(2, '0')}.${String(centiseconds % 100).padStart(2, '0')}`
}

onActivated(startRefresh)
onDeactivated(stopRefresh)
onUnmounted(stopRefresh)
</script>

<template>
  <div class="grid min-h-0 grid-cols-[minmax(0,3fr)_minmax(0,2fr)] gap-2">
    <Card class="grid min-h-0 min-w-0 grid-rows-[minmax(0,1fr)_auto] gap-2 rounded-lg bg-muted/50 p-2 shadow-none">
      <output class="min-w-0 self-center truncate text-center text-3xl font-semibold leading-none tabular-nums" aria-label="经过时间" aria-live="off">{{ format(elapsed) }}</output>
      <div class="flex justify-center gap-2">
        <Button size="xs" @click="toggle">{{ running ? '暂停' : elapsed ? '继续' : '开始' }}</Button>
        <Button v-if="running" size="xs" variant="secondary" @click="lap">分段</Button>
        <Button v-else size="xs" variant="secondary" :disabled="!elapsed" @click="reset">归零</Button>
      </div>
    </Card>
    <div class="flex min-h-0 min-w-0 flex-col gap-1 py-1">
      <p class="text-xs font-medium text-muted-foreground">分段记录</p>
      <ScrollArea v-if="laps.length" class="min-h-0 flex-1">
        <ol class="flex flex-col gap-1 pr-2">
          <li v-for="(time, index) in [...laps].reverse()" :key="laps.length - index" class="flex justify-between gap-1 rounded-md bg-muted/50 px-1.5 py-1 text-xs tabular-nums">
            <span class="text-muted-foreground">#{{ laps.length - index }}</span>
            <span>{{ format(time - (laps[laps.length - index - 2] ?? 0)) }}</span>
          </li>
        </ol>
      </ScrollArea>
    </div>
  </div>
</template>
