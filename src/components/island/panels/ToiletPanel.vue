<script lang="ts" setup>
import { Plus } from 'lucide-vue-next'
import { onMounted } from 'vue'
import { Button } from '@/components/ui/button'
import { useHealthStore } from '@/stores/health'

const health = useHealthStore()

onMounted(() => health.load())
</script>

<template>
  <!-- 小手 / 大手当日计数 -->
  <div class="flex h-full min-h-0 items-stretch gap-2">

    <div class="flex min-h-0 min-w-0 flex-1 flex-col">
      <div class="grid min-h-0 flex-1 grid-cols-2 gap-2">
        <div class="flex min-w-0 flex-col justify-between gap-2">
          <span class="text-sm font-medium">小手</span>
          <p class="text-3xl font-semibold leading-none tabular-nums">{{ health.counters.pee }} <span class="text-xs font-normal text-muted-foreground">次</span></p>
          <Button
            size="sm"
            class="h-8 w-full"
            aria-label="记录一次小手"
            @click="health.addPee()"
            ><Plus  />记录</Button
          >
        </div>
        <div class="flex min-w-0 flex-col justify-between gap-2">
          <span class="text-sm font-medium">大手</span>
          <p class="text-3xl font-semibold leading-none tabular-nums">{{ health.counters.poo }} <span class="text-xs font-normal text-muted-foreground">次</span></p>
          <Button
            size="sm"
            class="h-8 w-full"
            aria-label="记录一次大手"
            @click="health.addPoo()"
            ><Plus  />记录</Button
          >
        </div>
      </div>
    </div>
  </div>
</template>
