<script lang="ts" setup>
import { computed, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { toast } from 'vue-sonner'
import { Link, Rocket } from 'lucide-vue-next'
import { Button } from '@/components/ui/button'
import { ScrollArea } from '@/components/ui/scroll-area'
import { useQuickstartStore } from '@/stores/panelData'
import { useSettingsStore } from '@/stores/settings'
import { QUICKSTART_ICONS } from '@/lib/quickstartIcons'

const quickstart = useQuickstartStore()
const settings = useSettingsStore()
quickstart.load()

const groups = computed(() => [
  ...(settings.prefs.quickstartShowSystem ? [{ label: '系统启动项', items: quickstart.systemItems, custom: false }] : []),
  { label: '自定义', items: quickstart.customItems, custom: true },
])
const items = computed(() => groups.value.flatMap(group => group.items).filter(item => !item.icon))

const cacheKey = 'islet:quickstart-icons'
let iconCache: Record<string, string> = {}
try { iconCache = JSON.parse(localStorage.getItem(cacheKey) || '{}') } catch { /* 缓存损坏时重新读取 */ }
const icons = ref<Record<string, string>>({})
let iconRequest = 0
watch(items, async list => {
  const request = ++iconRequest
  icons.value = Object.fromEntries(list.filter(item => iconCache[item.path]).map(item => [item.id, iconCache[item.path]!]))
  const results = await Promise.all(list.map(async item => {
    if (iconCache[item.path]) return [item.id, iconCache[item.path]] as const
    try { const icon = await invoke<string | null>('get_launch_icon', { path: item.path }); if (icon) iconCache[item.path] = icon; return [item.id, icon] as const }
    catch { return [item.id, null] as const }
  }))
  try { localStorage.setItem(cacheKey, JSON.stringify(iconCache)) } catch { /* 缓存不可用时仍可显示图标 */ }
  if (request === iconRequest) icons.value = Object.fromEntries(results.filter((entry): entry is readonly [string, string] => !!entry[1]))
}, { immediate: true })

function open(path: string) {
  quickstart.launch(path).catch(() => toast.error('启动失败，请检查路径或链接'))
}

</script>

<template>
  <ScrollArea class="h-full" type="auto">
    <div class="flex flex-col gap-3 py-1 pr-2">
      <section v-for="group in groups" :key="group.label" class="flex flex-col gap-1.5">
        <h3 class="text-xs font-medium text-muted-foreground">{{ group.label }}</h3>
        <div v-if="group.items.length" class="grid grid-cols-4 gap-1.5">
          <Button v-for="item in group.items" :key="item.id" variant="outline"
            class="h-auto min-w-0 flex-col gap-1 rounded-xl bg-muted/40 px-1 py-1.5 has-[>svg]:px-1"
            :aria-label="item.name" :title="item.name" @click="open(item.path)"
          >
            <component :is="QUICKSTART_ICONS[item.icon.value].component" v-if="item.icon?.kind === 'library'" aria-hidden="true" />
            <span v-else-if="item.icon?.kind === 'emoji'" class="text-base leading-none" aria-hidden="true">{{ item.icon.value }}</span>
            <img v-else-if="icons[item.id]" :src="icons[item.id]" alt="" class="size-6 object-contain" />
            <Link v-else-if="/^https?:\/\//i.test(item.path)" />
            <Rocket v-else />
            <span v-if="group.custom" class="w-full truncate text-xs">{{ item.name }}</span>
          </Button>
        </div>
        <p v-else class="rounded-lg bg-muted/40 px-2 py-2 text-xs text-muted-foreground">
          {{ group.custom ? '还没有自定义启动项' : '暂无系统启动项' }}
        </p>
      </section>
    </div>
  </ScrollArea>
</template>
