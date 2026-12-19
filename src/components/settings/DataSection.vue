<script lang="ts" setup>
import { invoke } from '@tauri-apps/api/core'
import { computed, onMounted, ref } from 'vue'
import { toast } from 'vue-sonner'
import { FolderOpen } from 'lucide-vue-next'
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from '@/components/ui/alert-dialog'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { useClipboardStore } from '@/stores/clipboard'
import { useHealthStore } from '@/stores/health'
import { useSettingsStore } from '@/stores/settings'
import { useWeatherStore } from '@/stores/weather'
import { searchCities, type WeatherLocation } from '@/services/openMeteo'

const health = useHealthStore()
const clipboard = useClipboardStore()
const settings = useSettingsStore()
const weather = useWeatherStore()
const dataDir = ref('')
const cityDraft = ref('')
const cityResults = ref<WeatherLocation[]>([])
const citySearching = ref(false)
const cityError = ref('')

onMounted(async () => {
  cityDraft.value = settings.prefs.weatherCity
  await health.load()
  try {
    dataDir.value = await invoke<string>('get_data_dir')
  } catch {
    dataDir.value = ''
  }
})

async function findCity() {
  const city = cityDraft.value.trim()
  if (!city) return
  citySearching.value = true; cityError.value = ''; cityResults.value = []
  try { cityResults.value = await searchCities(city); if (!cityResults.value.length) cityError.value = '未找到匹配的城市' }
  catch { cityError.value = '城市查询失败，请检查网络后重试' }
  finally { citySearching.value = false }
}
function applyCity(city: WeatherLocation) {
  const label = [city.name, city.admin1, city.country].filter(Boolean).filter((v, i, all) => all.indexOf(v) === i).join(' · ')
  settings.set('weatherLocation', city)
  settings.set('weatherCity', label)
  cityDraft.value = label; cityResults.value = []
  weather.load(true)
  toast(`天气城市已选择「${label}」`)
}

// —— 备份与恢复：按类别导出 / 预检预览后按类别恢复 ——
/** 备份类别与展示文案（与 Rust 端 BACKUP_CATEGORIES 一致；剪贴板历史仅在内存，不纳入） */
const BACKUP_CATEGORY_LABELS: Record<string, string> = {
  preferences: '全部设置（含面板启用与顺序）',
  counters: '今日健康计数（喝水 / 上厕所 / 咖啡因）',
  transfer: '中转站路径（仅恢复引用，不包含原文件）',
  panels: '面板数据（倒数日、日程、快速启动、健康历史等）',
}
const ALL_CATEGORIES = Object.keys(BACKUP_CATEGORY_LABELS)
const exporting = ref(false)
const importing = ref(false)
const exportCategories = ref<string[]>([...ALL_CATEGORIES])
const lastExportText = computed(() => {
  const raw = settings.prefs.lastExportAt
  if (!raw) return ''
  const time = new Date(raw)
  return Number.isNaN(time.getTime()) ? '' : time.toLocaleString('zh-CN')
})
const exportDisabled = computed(() => exporting.value || importing.value || exportCategories.value.length === 0)

async function exportConfig() {
  if (!exportCategories.value.length) return
  exporting.value = true
  try {
    const defaultName = `islet-backup-${new Date().toISOString().slice(0, 10)}.json`
    const path = await invoke<string | null>('choose_save_path', { defaultName })
    if (!path) return
    await invoke('export_user_data', { path, categories: exportCategories.value })
    settings.set('lastExportAt', new Date().toISOString())
    toast.success(`已导出 ${exportCategories.value.length} 个类别到 ${path}`)
  } catch (e) {
    toast.error(e instanceof Error ? e.message : String(e))
  } finally {
    exporting.value = false
  }
}

// —— 导入：先预检，再由用户选择要恢复的类别 ——
interface PreviewCategory { key: string; label: string; items: number; available: boolean }
interface ImportPreview {
  version: string
  formatVersion: number
  exportedAt: string
  categories: PreviewCategory[]
  warnings: string[]
}
const pendingImportPath = ref('')
const importPreview = ref<ImportPreview | null>(null)
const importCategories = ref<string[]>([])

async function pickImportFile() {
  try {
    const path = await invoke<string | null>('choose_import_file')
    if (!path) return
    const preview = await invoke<ImportPreview>('inspect_import_file', { path })
    pendingImportPath.value = path
    importPreview.value = preview
    importCategories.value = preview.categories.filter((c) => c.available).map((c) => c.key)
  } catch (e) {
    pendingImportPath.value = ''
    importPreview.value = null
    toast.error(e instanceof Error ? e.message : String(e))
  }
}

function closeImportDialog() {
  pendingImportPath.value = ''
  importPreview.value = null
}

async function confirmImport() {
  if (!pendingImportPath.value || !importCategories.value.length) return
  importing.value = true
  const categories = [...importCategories.value]
  try {
    const result = await invoke<{ restored: number; categories: string[] }>('import_user_data', { path: pendingImportPath.value, categories })
    closeImportDialog()
    toast.success(`已恢复 ${result.categories.map((key) => BACKUP_CATEGORY_LABELS[key] ?? key).join('、')}，即将重启应用…`)
    // 重启失败时给出手动说明，不假装已完成
    window.setTimeout(() => {
      invoke('restart_app').catch(() => {
        toast.error('自动重启失败，请手动退出 Islet 灵岛后重新打开，以加载恢复的数据')
      })
    }, 1200)
  } catch (e) {
    toast.error(e instanceof Error ? e.message : String(e))
  } finally {
    importing.value = false
  }
}
</script>

<template>
  <div class="flex max-w-xl flex-col gap-6">
    <section class="flex flex-col gap-3">
      <h3 class="text-sm font-semibold">天气城市</h3>
      <div class="flex items-center gap-2">
        <Input
          v-model="cityDraft"
          class="w-48"
          placeholder="输入城市名，如：杭州"
          aria-label="天气城市"
          @keydown.enter="findCity"
        />
        <Button size="sm" :disabled="citySearching || !cityDraft.trim()" @click="findCity">{{ citySearching ? '查询中…' : '搜索' }}</Button>
      </div>
      <p v-if="cityError" class="text-xs text-destructive" role="status">{{ cityError }}</p>
      <div v-if="cityResults.length" class="flex max-h-40 flex-col overflow-auto rounded-md border"><Button v-for="city in cityResults" :key="`${city.latitude},${city.longitude}`" variant="ghost" class="h-auto justify-start whitespace-normal px-3 py-2 text-left" @click="applyCity(city)">{{ [city.name, city.admin1, city.country].filter(Boolean).filter((v, i, all) => all.indexOf(v) === i).join(' · ') }}</Button></div>
      <p class="text-xs text-muted-foreground">
        搜索后选择城市；天气数据来自 Open-Meteo。
      </p>
    </section>

    <section class="flex flex-col gap-2">
      <h3 class="text-sm font-semibold">数据存储位置</h3>
      <p class="flex items-center gap-2 rounded-lg border bg-muted/40 px-3 py-2 text-xs text-muted-foreground">
        <FolderOpen class="size-4 shrink-0" aria-hidden="true" />
        <span class="break-all">{{ dataDir || '安装根目录' }}</span>
      </p>
      <p class="text-xs text-muted-foreground">
        实际保存的内容：<code>setting/preferences.json</code>（全部设置）、<code>data/counters.json</code>（健康计数）、<code>data/transfer.json</code>（中转站路径）、<code>data/panels/*.json</code>（倒数日、日程、快速启动、健康历史等面板数据）。剪贴板历史只在内存中，不写入磁盘。卸载默认保留用户数据。
      </p>
    </section>

    <section class="flex flex-col gap-2">
      <h3 class="text-sm font-semibold">备份与恢复</h3>
      <div class="flex flex-col gap-1.5 rounded-lg border border-border px-3 py-2">
        <Label class="text-xs text-muted-foreground">导出类别</Label>
        <div v-for="(label, key) in BACKUP_CATEGORY_LABELS" :key="key" class="flex items-center gap-2">
          <Checkbox
            :id="`export-${key}`"
            :model-value="exportCategories.includes(key)"
            :disabled="exporting || importing"
            :aria-label="`导出${label}`"
            @update:model-value="(v) => { exportCategories = v ? [...exportCategories, key] : exportCategories.filter(item => item !== key) }"
          />
          <Label :for="`export-${key}`" class="cursor-pointer text-sm">{{ label }}</Label>
        </div>
      </div>
      <div class="flex items-center gap-2">
        <Button size="sm" :disabled="exportDisabled" @click="exportConfig">{{ exporting ? '导出中…' : '导出所选类别' }}</Button>
        <Button size="sm" variant="outline" :disabled="exporting || importing" @click="pickImportFile">导入备份…</Button>
      </div>
      <p class="text-xs text-muted-foreground">
        导出保存为带格式版本与导出时间的 JSON 备份，适合迁移到新机器；中转站只导出路径引用，不复制原文件。{{ lastExportText ? `最近成功导出：${lastExportText}。` : '尚未成功导出过。' }}
      </p>
      <!-- 导入预检与预览：确认前不写入任何数据 -->
      <Dialog :open="!!pendingImportPath && !!importPreview" @update:open="value => { if (!value) closeImportDialog() }">
        <DialogContent class="sm:max-w-md">
          <DialogHeader>
            <DialogTitle>恢复备份内容</DialogTitle>
            <DialogDescription>
              导出于 {{ importPreview?.exportedAt }} · 应用版本 {{ importPreview?.version }} · 格式 v{{ importPreview?.formatVersion }}。请选择要恢复的类别；所选类别将被整体替换，未选类别保持不变。
            </DialogDescription>
          </DialogHeader>
          <div class="flex flex-col gap-1.5">
            <div v-for="category in importPreview?.categories" :key="category.key" class="flex items-center gap-2">
              <Checkbox
                :id="`import-${category.key}`"
                :model-value="importCategories.includes(category.key)"
                :disabled="importing || !category.available"
                :aria-label="`恢复${BACKUP_CATEGORY_LABELS[category.key] ?? category.key}`"
                @update:model-value="(v) => { importCategories = v ? [...importCategories, category.key] : importCategories.filter(item => item !== category.key) }"
              />
              <Label :for="`import-${category.key}`" class="min-w-0 flex-1 cursor-pointer text-sm" :class="category.available ? '' : 'text-muted-foreground'">
                {{ BACKUP_CATEGORY_LABELS[category.key] ?? category.key }}
                <span class="text-xs text-muted-foreground">（{{ category.available ? `${category.items} 项` : '备份中无此数据' }}）</span>
              </Label>
            </div>
            <p v-if="importPreview?.warnings?.length" class="mt-1 text-xs text-destructive" role="status">{{ importPreview.warnings.join('；') }}</p>
          </div>
          <DialogFooter>
            <Button variant="outline" @click="closeImportDialog">取消</Button>
            <Button class="bg-destructive text-white hover:bg-destructive/90" :disabled="importing || !importCategories.length" @click="confirmImport">{{ importing ? '恢复中…' : `恢复 ${importCategories.length} 个类别并重启` }}</Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </section>

    <section class="flex flex-col gap-3">
      <h3 class="text-sm font-semibold">数据管理</h3>
      <div class="flex flex-col gap-2">
        <div class="flex items-center justify-between rounded-lg border px-3 py-2.5">
          <div>
            <p class="text-sm">喝水 / 上厕所计数</p>
            <p class="text-xs text-muted-foreground">
              当前：水 {{ health.counters.water }} 杯 · 小手 {{ health.counters.pee }} 次 · 大手
              {{ health.counters.poo }} 次
            </p>
          </div>
          <AlertDialog>
            <AlertDialogTrigger as-child>
              <Button variant="destructive" size="sm" aria-label="清零今日健康计数">清零</Button>
            </AlertDialogTrigger>
            <AlertDialogContent>
              <AlertDialogHeader>
                <AlertDialogTitle>清零今日健康计数？</AlertDialogTitle>
                <AlertDialogDescription>
                  将把今天的喝水杯数与小手、大手次数清零，此操作不可恢复。
                </AlertDialogDescription>
              </AlertDialogHeader>
              <AlertDialogFooter>
                <AlertDialogCancel>取消</AlertDialogCancel>
                <AlertDialogAction
                  class="bg-destructive text-white hover:bg-destructive/90"
                  @click="
                    health.resetAll();
                    toast('今日健康计数已清零')
                  "
                  >清零</AlertDialogAction
                >
              </AlertDialogFooter>
            </AlertDialogContent>
          </AlertDialog>
        </div>

        <div class="flex items-center justify-between rounded-lg border px-3 py-2.5">
          <div>
            <p class="text-sm">剪贴板历史</p>
            <p class="text-xs text-muted-foreground">仅本次运行期间；清空会同步至灵动岛窗口</p>
          </div>
          <AlertDialog>
            <AlertDialogTrigger as-child>
              <Button
                variant="destructive"
                size="sm"
                aria-label="清空剪贴板历史"
                >清空</Button
              >
            </AlertDialogTrigger>
            <AlertDialogContent>
              <AlertDialogHeader>
                <AlertDialogTitle>清空剪贴板历史？</AlertDialogTitle>
                <AlertDialogDescription>
                  将删除本次运行中的全部历史记录，此操作不可恢复。
                </AlertDialogDescription>
              </AlertDialogHeader>
              <AlertDialogFooter>
                <AlertDialogCancel>取消</AlertDialogCancel>
                <AlertDialogAction
                  class="bg-destructive text-white hover:bg-destructive/90"
                  @click="
                    clipboard.clear();
                    toast('剪贴板历史已清空')
                  "
                  >清空</AlertDialogAction
                >
              </AlertDialogFooter>
            </AlertDialogContent>
          </AlertDialog>
        </div>
      </div>
    </section>
  </div>
</template>
