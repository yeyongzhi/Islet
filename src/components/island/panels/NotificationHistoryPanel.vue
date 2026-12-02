<script setup lang="ts">
import { BellRing } from 'lucide-vue-next'
import { Button } from '@/components/ui/button'
import { Card } from '@/components/ui/card'
import { ScrollArea } from '@/components/ui/scroll-area'
import { useNotifyStore } from '@/stores/notify'
import { useSettingsStore } from '@/stores/settings'

const notify = useNotifyStore()
const settings = useSettingsStore()
const formatter = new Intl.DateTimeFormat('zh-CN', {
  month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit', hourCycle: 'h23',
})
</script>

<template>
  <div class="flex min-h-0 flex-col gap-1">
    <ScrollArea v-if="settings.prefs.notifyHistoryEnabled && notify.history.length" class="min-h-0 flex-1">
      <ul class="flex flex-col gap-1 pr-2">
        <li v-for="entry in notify.history" :key="`${entry.kind}-${entry.time}`" class="flex min-w-0 items-center gap-1.5 rounded-lg bg-muted/50 px-2 py-1.5">
          <BellRing class="size-4 shrink-0 text-primary" aria-hidden="true" />
          <span class="min-w-0 flex-1 truncate text-xs" :title="entry.text">{{ entry.text }}</span>
          <time class="shrink-0 text-xs text-muted-foreground tabular-nums" :datetime="new Date(entry.time).toISOString()">{{ formatter.format(entry.time) }}</time>
        </li>
      </ul>
    </ScrollArea>
    <Card v-else class="min-h-0 flex-1 items-center justify-center gap-1.5 rounded-lg bg-muted/50 p-2 text-center shadow-none">
      <BellRing class="size-4 text-primary" aria-hidden="true" />
      <p v-if="settings.prefs.notifyHistoryEnabled" class="text-xs text-muted-foreground">本次运行暂无通知记录</p>
      <template v-else>
        <p class="text-xs text-muted-foreground">开启后可回看本次运行中的灵岛通知</p>
        <Button size="xs" @click="settings.set('notifyHistoryEnabled', true)">开启通知历史</Button>
      </template>
    </Card>
  </div>
</template>
