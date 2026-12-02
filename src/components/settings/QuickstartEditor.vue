<script lang="ts" setup>
import { computed, ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { FolderOpen, Plus, Rocket, Trash2 } from 'lucide-vue-next'
import { toast } from 'vue-sonner'
import { Button } from '@/components/ui/button'
import { Dialog, DialogClose, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Select, SelectContent, SelectGroup, SelectItem, SelectLabel, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Switch } from '@/components/ui/switch'
import { QUICKSTART_EMOJIS, QUICKSTART_ICONS, parseQuickstartIcon } from '@/lib/quickstartIcons'
import { useQuickstartStore, type QuickstartItem } from '@/stores/panelData'
import { useSettingsStore } from '@/stores/settings'

const quickstart = useQuickstartStore()
const settings = useSettingsStore()
void quickstart.load()

const dialogOpen = ref(false)
const nameDraft = ref('')
const pathDraft = ref('')
const iconDraft = ref('auto')
const editingId = ref<string | null>(null)
const choosingFile = ref(false)
const libraryIcons = Object.entries(QUICKSTART_ICONS)
const canSave = computed(() => !!quickstart.data && !!nameDraft.value.trim() && !!pathDraft.value.trim() && !choosingFile.value)

function openEditor(item?: QuickstartItem) {
  editingId.value = item?.id ?? null
  nameDraft.value = item?.name ?? ''
  pathDraft.value = item?.path ?? ''
  iconDraft.value = item?.icon ? `${item.icon.kind}:${item.icon.value}` : 'auto'
  dialogOpen.value = true
}

async function browse() {
  if (choosingFile.value) return
  choosingFile.value = true
  try {
    const path = await invoke<string | null>('choose_quickstart_file')
    if (!path || !dialogOpen.value) return
    pathDraft.value = path
    if (!nameDraft.value.trim()) nameDraft.value = path.split(/[\\/]/).at(-1) ?? path
  } catch { toast.error('无法选择本机文件') }
  finally { choosingFile.value = false }
}

function save() {
  if (!canSave.value) return
  const name = nameDraft.value.trim()
  const path = pathDraft.value.trim()
  const [kind, value] = iconDraft.value.split(':')
  const icon = parseQuickstartIcon({ kind, value })
  if (editingId.value) quickstart.update(editingId.value, name, path, icon)
  else quickstart.add(name, path, icon)
  dialogOpen.value = false
}
</script>

<template>
  <div class="flex flex-col gap-4">
    <p v-if="quickstart.error" role="status" class="text-xs text-destructive">{{ quickstart.error }}</p>
    <section class="flex flex-col gap-2">
      <div class="flex items-center justify-between gap-2">
        <h3 class="text-sm font-medium">自定义</h3>
        <Button size="sm" :disabled="!quickstart.data || choosingFile" @click="openEditor()">
          <Plus aria-hidden="true" />添加启动项
        </Button>
      </div>
      <div v-for="item in quickstart.customItems" :key="item.id" class="flex items-center gap-2 rounded-lg border px-3 py-2">
        <component :is="QUICKSTART_ICONS[item.icon.value].component" v-if="item.icon?.kind === 'library'" class="size-4 shrink-0 text-muted-foreground" aria-hidden="true" />
        <span v-else-if="item.icon?.kind === 'emoji'" class="size-4 shrink-0 text-center leading-none" aria-hidden="true">{{ item.icon.value }}</span>
        <Rocket v-else class="size-4 shrink-0 text-muted-foreground" aria-hidden="true" />
        <div class="min-w-0 flex-1">
          <p class="truncate text-sm font-medium">{{ item.name }}</p>
          <p class="truncate text-xs text-muted-foreground" :title="item.path">{{ item.path }}</p>
        </div>
        <Button variant="ghost" size="sm" :disabled="choosingFile" @click="openEditor(item)">编辑</Button>
        <Button variant="ghost" size="icon" class="size-7 shrink-0 text-muted-foreground" :aria-label="`删除 ${item.name}`" :title="`删除 ${item.name}`" @click="quickstart.remove(item.id)">
          <Trash2 aria-hidden="true" />
        </Button>
      </div>
      <p v-if="!quickstart.customItems.length" class="text-xs text-muted-foreground">暂无自定义启动项</p>
    </section>

    <section class="flex flex-col gap-2">
      <div class="flex items-center justify-between gap-2">
        <h3 class="text-sm font-medium">系统启动项</h3>
        <div class="flex items-center gap-2">
          <Label for="quickstart-show-system" class="text-xs text-muted-foreground">在面板中显示</Label>
          <Switch id="quickstart-show-system" :model-value="settings.prefs.quickstartShowSystem" @update:model-value="settings.set('quickstartShowSystem', !!$event)" />
        </div>
      </div>
      <div v-for="item in quickstart.systemItems" :key="item.id" class="flex items-center gap-2 rounded-lg border px-3 py-2">
        <Rocket class="size-4 shrink-0 text-muted-foreground" aria-hidden="true" />
        <div class="min-w-0 flex-1">
          <p class="truncate text-sm font-medium">{{ item.name }}</p>
          <p class="truncate text-xs text-muted-foreground" :title="item.path">{{ item.path }}</p>
        </div>
      </div>
    </section>

    <Dialog v-model:open="dialogOpen">
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{{ editingId ? '编辑启动项' : '添加启动项' }}</DialogTitle>
          <DialogDescription>输入网址，或浏览选择应用程序、快捷方式和本机文件。</DialogDescription>
        </DialogHeader>
        <form class="flex flex-col gap-4" @submit.prevent="save">
          <div class="flex flex-col gap-2">
            <Label for="quickstart-name">名称</Label>
            <Input id="quickstart-name" v-model="nameDraft" placeholder="如网易云音乐" />
          </div>
          <div class="flex flex-col gap-2">
            <Label for="quickstart-path">路径或网址</Label>
            <div class="flex gap-2">
              <Input id="quickstart-path" v-model="pathDraft" class="min-w-0 flex-1" placeholder="https://…" />
              <Button type="button" variant="outline" :disabled="choosingFile" @click="browse"><FolderOpen aria-hidden="true" />浏览</Button>
            </div>
          </div>
          <div class="flex flex-col gap-2">
            <Label for="quickstart-icon">图标</Label>
            <Select v-model="iconDraft">
              <SelectTrigger id="quickstart-icon" class="w-full"><SelectValue /></SelectTrigger>
              <SelectContent class="max-h-64">
                <SelectGroup><SelectItem value="auto">自动识别</SelectItem></SelectGroup>
                <SelectGroup>
                  <SelectLabel>组件库图标</SelectLabel>
                  <SelectItem v-for="[key, icon] in libraryIcons" :key="key" :value="`library:${key}`">
                    <component :is="icon.component" class="size-4" aria-hidden="true" />{{ icon.label }}
                  </SelectItem>
                </SelectGroup>
                <SelectGroup>
                  <SelectLabel>Emoji</SelectLabel>
                  <SelectItem v-for="emoji in QUICKSTART_EMOJIS" :key="emoji" :value="`emoji:${emoji}`">{{ emoji }}</SelectItem>
                </SelectGroup>
              </SelectContent>
            </Select>
          </div>
          <DialogFooter>
            <DialogClose as-child><Button type="button" variant="outline">取消</Button></DialogClose>
            <Button type="submit" :disabled="!canSave">{{ editingId ? '保存修改' : '添加' }}</Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  </div>
</template>
