<script lang="ts" setup>
import { Copy, Pause, Pin, Play, Trash2 } from 'lucide-vue-next'
import { computed, onMounted, ref } from 'vue'
import { toast } from 'vue-sonner'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { useSettingsStore } from '@/stores/settings'
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from '@/components/ui/alert-dialog'
import { ScrollArea } from '@/components/ui/scroll-area'
import { useClipboardStore } from '@/stores/clipboard'

const clipboard = useClipboardStore()
const settings = useSettingsStore()
const query = ref('')
const visibleItems = computed(() => clipboard.items.filter((item) => item.text.toLocaleLowerCase().includes(query.value.trim().toLocaleLowerCase())))

onMounted(() => clipboard.init())

async function copyItem(text: string) {
  try { await clipboard.copy(text) }
  catch { toast.error('复制失败，请重试') }
}
</script>

<template>
  <!-- 剪贴板历史面板 -->
  <div class="flex h-full min-h-0 flex-col gap-2">
    <div class="flex items-center gap-2">
      <div class="flex shrink-0 items-center gap-2">
        <Badge variant="secondary">{{ clipboard.items.length }} 条</Badge>
        <span v-if="clipboard.error || !settings.prefs.clipboardEnabled" class="text-xs text-muted-foreground">{{ clipboard.error || '已暂停' }}</span>
        <Button v-if="clipboard.error" size="sm" class="h-7 text-xs" @click="clipboard.retry()">重试</Button>
        <Tooltip>
          <TooltipTrigger as-child>
            <!-- 暂停/恢复：与设置页「记录剪贴板」开关共用同一偏好，跨窗口同步 -->
            <Button
              variant="ghost"
              size="icon"
              class="size-7 shrink-0"
              :aria-label="settings.prefs.clipboardEnabled ? '暂停记录剪贴板' : '恢复记录剪贴板'"
              @click="settings.set('clipboardEnabled', !settings.prefs.clipboardEnabled)"
            >
              <Pause v-if="settings.prefs.clipboardEnabled" />
              <Play v-else />
            </Button>
          </TooltipTrigger>
          <TooltipContent>{{ settings.prefs.clipboardEnabled ? '暂停记录剪贴板' : '恢复记录剪贴板' }}</TooltipContent>
        </Tooltip>
      </div>
      <Input v-model="query" class="h-7 min-w-0 flex-1 text-xs" aria-label="搜索剪贴板历史" placeholder="搜索历史" />
      <AlertDialog>
        <AlertDialogTrigger as-child>
          <Button
            variant="ghost"
            size="icon"
            class="size-7 shrink-0 text-destructive hover:bg-destructive/15 hover:text-destructive"
            :disabled="clipboard.items.length === 0"
            aria-label="清空剪贴板历史"
          >
            <Trash2  />
          </Button>
        </AlertDialogTrigger>
        <AlertDialogContent class="z-50">
          <AlertDialogHeader>
            <AlertDialogTitle>清空剪贴板历史？</AlertDialogTitle>
            <AlertDialogDescription>
              将删除全部 {{ clipboard.items.length }} 条历史记录，此操作不可恢复。
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>取消</AlertDialogCancel>
            <AlertDialogAction
              class="bg-destructive text-white hover:bg-destructive/90"
              @click="clipboard.clear()"
              >清空</AlertDialogAction
            >
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>

    <!-- 历史列表 -->
    <ScrollArea class="min-h-0 flex-1 border-t border-border">
      <div v-if="clipboard.items.length === 0" class="flex h-full min-h-24 items-center justify-center">
        <p class="text-sm text-muted-foreground">暂无剪贴板历史，复制文本后自动收集</p>
      </div>
      <div v-else-if="visibleItems.length" class="flex flex-col gap-1">
        <div
          v-for="item in visibleItems"
          :key="item.id"
          class="group flex w-full items-center gap-1 rounded-md"
        >
          <Button variant="ghost" class="h-8 min-w-0 flex-1 justify-start px-2" :aria-label="`复制：${item.text.slice(0, 30)}`" @click="copyItem(item.text)">
            <Copy  /><span class="min-w-0 truncate text-xs">{{ item.text }}</span>
          </Button>
          <Button variant="ghost" size="icon" class="size-7 shrink-0" :aria-label="item.pinned ? '取消固定' : '固定条目'" @click="clipboard.togglePin(item.id)"><Pin :class="item.pinned ? 'text-primary' : 'opacity-60'" /></Button>
          <AlertDialog><AlertDialogTrigger as-child><Button variant="ghost" size="icon" class="size-7 shrink-0 text-destructive" aria-label="删除条目"><Trash2  /></Button></AlertDialogTrigger><AlertDialogContent><AlertDialogHeader><AlertDialogTitle>删除这条剪贴板记录？</AlertDialogTitle><AlertDialogDescription>此操作不会更改系统剪贴板。</AlertDialogDescription></AlertDialogHeader><AlertDialogFooter><AlertDialogCancel>取消</AlertDialogCancel><AlertDialogAction class="bg-destructive text-destructive-foreground" @click="clipboard.remove(item.id)">删除</AlertDialogAction></AlertDialogFooter></AlertDialogContent></AlertDialog>
        </div>
      </div>
      <p v-else class="p-3 text-xs text-muted-foreground">没有匹配的记录</p>
    </ScrollArea>
  </div>
</template>
