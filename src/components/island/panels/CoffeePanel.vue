<script setup lang="ts">
import { Coffee, Minus, Plus } from 'lucide-vue-next'
import { computed, onMounted } from 'vue'
import { Progress } from '@/components/ui/progress'
import { Button } from '@/components/ui/button'
import { useHealthStore } from '@/stores/health'
import { useSettingsStore } from '@/stores/settings'

const health = useHealthStore()
const settings = useSettingsStore()
onMounted(() => health.load())

const goal = computed(() => Number(settings.getPanelOption('coffee', 'dailyGoal', '2')) || 2)
const pct = computed(() => Math.min(100, Math.round(health.counters.coffee / goal.value * 100)))
const remaining = computed(() => Math.max(0, goal.value - health.counters.coffee))
</script>

<template>
  <div class="flex h-full min-h-0 items-stretch gap-2">
    <div class="flex min-h-0 min-w-0 flex-1 flex-col justify-between gap-2">
      <p class="whitespace-nowrap text-sm text-muted-foreground tabular-nums"><span class="text-3xl font-semibold text-foreground">{{ health.counters.coffee }}</span> / {{ goal }} 杯</p>
      <div class="flex items-center gap-1" aria-hidden="true">
        <Coffee v-for="cup in goal" :key="cup" class="size-4" :class="cup <= health.counters.coffee ? 'text-primary' : 'text-muted-foreground/30'" />
      </div>
      <Progress :model-value="pct" class="h-1.5" aria-label="今日咖啡目标进度" />
      <p class="text-xs text-muted-foreground">{{ remaining ? `还差 ${remaining} 杯` : '今日目标已达成' }} · 咖啡因每日建议不超过 400mg</p>
      <div class="flex items-center gap-2">
        <Button size="sm" class="h-8 flex-1 text-sm" aria-label="记一杯咖啡" @click="health.addCoffee()"><Plus />1 杯</Button>
        <Button variant="ghost" size="sm" class="h-8 flex-1 text-sm" aria-label="减一杯（记错时撤销）" @click="health.removeCoffee()"><Minus />1 杯</Button>
      </div>
    </div>
  </div>
</template>
