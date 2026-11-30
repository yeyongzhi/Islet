<script lang="ts" setup>
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { onMounted, ref } from 'vue'
import { getVersion } from '@tauri-apps/api/app'
import { invoke } from '@tauri-apps/api/core'
import { Check, Copy, ExternalLink, Github, RefreshCw } from 'lucide-vue-next'
import { Button } from '@/components/ui/button'
import { toast } from 'vue-sonner'
import { Switch } from '@/components/ui/switch'
import { useSettingsStore } from '@/stores/settings'
import { useUpdateStore } from '@/stores/update'

const REPOSITORY = 'https://github.com/yeyongzhi/Islet'
const WEBSITE = 'https://yeyongzhi.github.io/Islet/'
const CHANGELOG = `${WEBSITE}changelog`
const version = ref('0.1.0-beta.5')
const settings = useSettingsStore()
const update = useUpdateStore()

onMounted(async () => {
  try {
    version.value = await getVersion()
  } catch {
    // 非 Tauri 环境使用前端默认版本
  }
})

async function openExternal(url: string) {
  try {
    await invoke('launch_path', { path: url })
  } catch {
    toast.error('无法打开链接')
  }
}

async function copyVersion() {
  try {
    await invoke('write_clipboard', { text: version.value })
    toast.success('版本号已复制')
  } catch {
    toast.error('复制失败，请重试')
  }
}

</script>

<template>
  <div class="flex max-w-xl flex-col gap-5">
    <section class="flex items-center gap-3">
      <img src="/islet-icon.png" alt="" class="size-12 shrink-0 rounded-2xl object-cover" />
      <div class="min-w-0 flex-1">
        <div class="flex items-center gap-1"><h2 class="text-lg font-semibold">Islet <span class="text-muted-foreground">灵岛</span></h2><Tooltip><TooltipTrigger as-child><Button variant="ghost" size="icon" class="size-7" aria-label="打开 Islet 网站" @click="openExternal(WEBSITE)"><ExternalLink class="size-4" /></Button></TooltipTrigger><TooltipContent>打开 Islet 网站</TooltipContent></Tooltip></div>
        <p class="text-xs text-muted-foreground">Windows 桌面灵动岛：日历、天气、专注与健康</p>
      </div>
      <Tooltip><TooltipTrigger as-child><Button variant="outline" size="icon" class="size-9 shrink-0" aria-label="前往 GitHub 项目仓库" @click="openExternal(REPOSITORY)">
        <Github class="size-4" aria-hidden="true" />
      </Button></TooltipTrigger><TooltipContent>前往 GitHub 项目仓库</TooltipContent></Tooltip>
    </section>

    <section class="flex flex-col gap-3">
      <div class="flex items-center justify-between rounded-lg border px-3 py-2.5 text-sm">
        <span class="text-muted-foreground">当前版本</span>
        <div class="flex items-center gap-1">
          <span class="font-medium tabular-nums">v{{ version }}</span>
          <Tooltip><TooltipTrigger as-child><Button variant="ghost" size="icon" class="size-7" aria-label="复制版本号" @click="copyVersion">
            <Copy class="size-4" aria-hidden="true" />
          </Button></TooltipTrigger><TooltipContent>复制版本号</TooltipContent></Tooltip>
        </div>
      </div>

      <div class="flex flex-wrap items-center gap-2">
        <Button variant="outline" size="sm" :disabled="update.busy" @click="update.check(false)">
          <RefreshCw class="size-4" :class="update.busy ? 'animate-spin' : ''" aria-hidden="true" />
          {{ update.busy ? '正在处理…' : '检查更新' }}
        </Button>
        <Button v-if="['available', 'ready'].includes(update.stage) && !update.busy" variant="outline" size="sm" @click="update.dialogOpen = true">{{ update.stage === 'ready' ? '安装更新' : '下载更新' }}</Button>
        <Button variant="outline" size="sm" @click="openExternal(CHANGELOG)">
          <ExternalLink class="size-4" aria-hidden="true" />
          查看更新日志
        </Button>
      </div>
      <div class="flex items-center justify-between gap-3 rounded-lg border p-3"><div><p class="text-sm">自动下载更新</p><p class="text-xs text-muted-foreground">启动时发现新版本后自动下载，安装前仍会征求确认。</p></div><Switch :model-value="settings.prefs.autoDownloadUpdate" aria-label="自动下载更新" @update:model-value="v => settings.set('autoDownloadUpdate', !!v)" /></div>
      <p v-if="update.message" class="flex items-center gap-1.5 text-xs text-muted-foreground" role="status">
        <Check v-if="update.message === '当前已是最新版本'" class="size-4 text-emerald-500" aria-hidden="true" />
        {{ update.message }}
      </p>
      <p class="text-xs text-muted-foreground">本应用使用小米 MiSans 字体。</p>
      <section v-if="update.changelog" class="rounded-lg border p-3"><h3 class="text-sm font-semibold">新版本更新日志</h3><p class="mt-2 whitespace-pre-line text-xs text-muted-foreground">{{ update.changelog }}</p></section>
    </section>
  </div>
</template>
