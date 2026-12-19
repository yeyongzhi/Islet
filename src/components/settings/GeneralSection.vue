<script lang="ts" setup>
import { compactDisplayWidth } from '@/lib/compactLayout'
import { computed, onMounted, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { toast } from 'vue-sonner'
import { Button } from '@/components/ui/button'
import { Slider } from '@/components/ui/slider'
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group'
import { Label } from '@/components/ui/label'
import { Switch } from '@/components/ui/switch'
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs'
import HotkeyField from '@/components/settings/HotkeyField.vue'
import { useSettingsStore, PANEL_SIZES, type CompactStyle, type IslandEdge, type PanelIndicatorStyle, type WindowDisplayMode } from '@/stores/settings'
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'

const settings = useSettingsStore()

const POSITION_OPTIONS: { value: IslandEdge; label: string }[] = [
  { value: 'top', label: '顶部' },
  { value: 'left', label: '左侧' },
  { value: 'right', label: '右侧' },
]

// —— 开机自启动（autostart 插件，注册表方式，无需持久化偏好） ——
const autoStart = ref(false)
const autoStartBusy = ref(false)
const monitors = ref<Array<{ id: string; label: string }>>([])
const monitorError = ref('')
const changingMonitor = ref(false)
const hotkeyStatus = ref<Record<string, boolean> | null>(null)

function refreshHotkeyStatus() {
  window.setTimeout(async () => {
    try { hotkeyStatus.value = await invoke<Record<string, boolean>>('get_hotkey_status') } catch { hotkeyStatus.value = null }
  }, 500)
}
watch(() => [settings.prefs.hotkeys.toggle, settings.prefs.hotkeys.settings], refreshHotkeyStatus)
const systemFonts = ref<string[]>([])
const fontError = ref('')

onMounted(async () => {
  try { systemFonts.value = await invoke<string[]>('list_system_fonts') } catch { fontError.value = '无法读取系统字体，当前字体设置仍会保留' }
  try { monitors.value = await invoke<Array<{ id: string; label: string }>>('list_island_monitors') } catch { monitorError.value = '无法读取显示器列表' }
  try { hotkeyStatus.value = await invoke<Record<string, boolean>>('get_hotkey_status') } catch { hotkeyStatus.value = null }
  try {
    autoStart.value = await invoke<boolean>('plugin:autostart|is_enabled')
  } catch {
    // 非 Tauri 环境忽略
  }
  try {
    const s = await invoke<{ width: number; height: number }>('get_screen_size')
    screen.value = s
  } catch {
    // 非 Tauri 环境使用默认值
  }
})

async function selectMonitor(name: string) {
  if (changingMonitor.value) return
  changingMonitor.value = true
  try {
    if (name === 'all') {
      settings.set('showOnAllMonitors', true)
    } else {
      await invoke('select_island_monitor', { name })
      settings.set('monitorName', name)
      settings.set('showOnAllMonitors', false)
      screen.value = await invoke<{ width: number; height: number }>('get_screen_size')
      applyOffsetPct(50)
    }
    monitorError.value = ''
  } catch { monitorError.value = '切换显示器失败，请重试' }
  finally { changingMonitor.value = false }
}

// —— 重置位置：回主显示器顶部居中；失败提示错误，不伪造成功 ——
const resettingPosition = ref(false)
async function resetPosition() {
  if (resettingPosition.value) return
  resettingPosition.value = true
  try {
    const result = await invoke<{ edge: IslandEdge; offset: number; monitor: string }>('reset_island_position')
    settings.set('showOnAllMonitors', false)
    settings.set('monitorName', result.monitor)
    settings.updateIslandLayout(result.edge, result.offset)
    screen.value = await invoke<{ width: number; height: number }>('get_screen_size')
    monitorError.value = ''
    toast('已重置到主显示器顶部居中')
  } catch {
    monitorError.value = '重置位置失败，请重试'
  } finally {
    resettingPosition.value = false
  }
}

// —— 停靠位置与沿边偏移 ——
const screen = ref({ width: 1280, height: 800 })

const isSide = computed(() => settings.prefs.islandEdge === 'left' || settings.prefs.islandEdge === 'right')
const offsetPct = computed(() => {
  const along = isSide.value ? screen.value.height : screen.value.width
  return Math.min(100, Math.max(0, Math.round(settings.prefs.islandOffset / along * 100)))
})

/** 偏移在停靠边上的百分比（中心点） */
function applyOffsetPct(pct: number) {
  const clamped = Math.min(100, Math.max(0, Math.round(pct)))
  const along = isSide.value ? screen.value.height : screen.value.width
  const offset = (along * clamped) / 100
  if (settings.prefs.showOnAllMonitors || (!isSide.value && settings.prefs.compactLyricsEnabled)) {
    // 横向歌词宽度由主窗口测量，随偏移一起使用主窗口的布局参数。
    settings.updateIslandLayout(settings.prefs.islandEdge, offset)
    return
  }
  // 实时预览：直接应用布局，不等偏好广播（广播仍会持久化最终位置）
  const size = PANEL_SIZES[settings.prefs.panelSize] ?? PANEL_SIZES.medium
  invoke('apply_island_layout', {
    edge: settings.prefs.islandEdge,
    expanded: false,
    offset,
    compactWidth: compactDisplayWidth(settings.prefs),
    panelWidth: size.w,
    panelHeight: size.h,
    edgeGap: settings.prefs.compactStyle === 'notch' || settings.prefs.edgeAttached ? 0 : 8,
  }).catch(() => {})
  settings.updateIslandLayout(settings.prefs.islandEdge, offset)
}

// —— 开机自启动 ——
async function setAutoStart(enabled: boolean) {
  if (autoStartBusy.value) return
  autoStartBusy.value = true
  try {
    await invoke(enabled ? 'plugin:autostart|enable' : 'plugin:autostart|disable')
    autoStart.value = enabled
  } catch {
    // 失败时回弹开关
    autoStart.value = !enabled
  } finally {
    autoStartBusy.value = false
  }
}
</script>

<template>
  <div class="flex max-w-xl flex-col gap-6">
    <section class="flex flex-col gap-3">
      <h3 class="text-sm font-semibold">界面显示</h3>
      <div class="flex items-center gap-3">
        <span class="w-20 shrink-0 text-sm">背景透明度</span>
        <Slider :model-value="[100 - settings.prefs.backgroundOpacity]" :min="0" :max="100" :step="1" aria-label="背景透明度" @update:model-value="v => { if (v?.[0] !== undefined) settings.set('backgroundOpacity', 100 - v[0]) }" />
        <span class="w-10 shrink-0 text-right text-sm tabular-nums">{{ 100 - settings.prefs.backgroundOpacity }}%</span>
      </div>
      <p class="text-xs text-muted-foreground">调整灵动岛背景的透明程度，不影响文字和图标。</p>
      <div class="flex items-center justify-between gap-3">
        <span class="text-sm">界面字体</span>
        <Select :model-value="settings.prefs.fontFamily || '__misans__'" @update:model-value="v => settings.set('fontFamily', v === '__misans__' ? '' : String(v))">
          <SelectTrigger class="w-56" aria-label="界面字体"><SelectValue placeholder="MiSans（内置）" /></SelectTrigger>
          <SelectContent><SelectGroup>
            <SelectItem value="__misans__"><span style="font-family: 'Islet MiSans', sans-serif">MiSans（内置） · 字体预览 Aa 123</span></SelectItem>
            <SelectItem value="__system__">系统默认</SelectItem>
            <SelectItem v-if="settings.prefs.fontFamily && settings.prefs.fontFamily !== '__system__' && !systemFonts.includes(settings.prefs.fontFamily)" :value="settings.prefs.fontFamily">{{ settings.prefs.fontFamily }}（不可用）</SelectItem>
            <SelectItem v-for="font in systemFonts" :key="font" :value="font"><span :style="{ fontFamily: JSON.stringify(font) }">{{ font }} · 字体预览 Aa 123</span></SelectItem>
          </SelectGroup></SelectContent>
        </Select>
      </div>
      <p class="text-xs text-muted-foreground">内置 MiSans 覆盖灵动岛与设置窗口，也可切换为系统字体。</p>
      <p v-if="fontError" class="text-xs text-destructive">{{ fontError }}</p>
    </section>
    <section class="flex flex-col gap-3">
      <h3 class="text-sm font-semibold">收起与展开</h3>
      <div class="flex flex-col gap-2">
        <span class="text-sm">收起样式</span>
        <RadioGroup :model-value="settings.prefs.compactStyle" aria-label="收起样式" class="grid grid-cols-3 gap-3" @update:model-value="v => settings.set('compactStyle', v as CompactStyle)">
          <Label v-for="option in [{ value: 'notch', label: '刘海' }, { value: 'capsule', label: '胶囊' }, { value: 'indicator', label: '指示条' }]" :key="option.value" :for="`compact-style-${option.value}`" class="flex cursor-pointer flex-col items-center gap-2 rounded-lg border p-2" :class="settings.prefs.compactStyle === option.value ? 'border-primary' : 'border-border'">
            <span class="flex h-12 w-full items-start justify-center overflow-hidden rounded-md bg-muted pt-1" aria-hidden="true">
              <span v-if="option.value === 'notch'" class="h-3 w-16 rounded-b-md bg-foreground" />
              <span v-else-if="option.value === 'capsule'" class="h-3 w-16 rounded-full bg-foreground" />
              <span v-else class="mt-1 h-1 w-10 rounded-full bg-foreground" />
            </span>
            <span class="flex items-center gap-2"><RadioGroupItem :id="`compact-style-${option.value}`" :value="option.value" />{{ option.label }}</span>
          </Label>
        </RadioGroup>
        <p class="text-xs text-muted-foreground">指示条收起时隐藏胶囊内容，悬停或点击可展开。</p>
      </div>
      <div class="flex items-center justify-between gap-3">
        <span class="text-sm">展开方式</span>
        <Select :model-value="settings.prefs.expandMode" @update:model-value="(v) => settings.set('expandMode', v as 'hover' | 'click')">
          <SelectTrigger class="w-44" aria-label="展开方式"><SelectValue /></SelectTrigger>
          <SelectContent><SelectGroup><SelectItem value="hover">悬停展开</SelectItem><SelectItem value="click">点击展开</SelectItem></SelectGroup></SelectContent>
        </Select>
      </div>
      <div class="flex items-center justify-between gap-3"><div><p class="text-sm">快捷切换面板</p><p class="text-xs text-muted-foreground">在面板顶部显示快捷选择入口</p></div><Switch :model-value="settings.prefs.quickPanelSwitch" aria-label="快捷切换面板" @update:model-value="v => settings.set('quickPanelSwitch', !!v)" /></div>
      <div class="flex items-center justify-between gap-3"><div><p class="text-sm">面板内滚轮切换</p><p class="text-xs text-muted-foreground">在内容区滚轮切换；可滚动的列表、输入框和滑块保留自身操作</p></div><Switch :model-value="settings.prefs.panelContentWheelSwitch" aria-label="面板内滚轮切换" @update:model-value="v => settings.set('panelContentWheelSwitch', !!v)" /></div>
      <p class="text-xs text-muted-foreground">点击底部点位或文字可切换面板；在顶部或底部滚动鼠标滚轮也可切换。灵动岛获得焦点时，可按 Ctrl + 左右方向键切换；启用顶部快捷入口可从列表选择。</p>
      <div class="flex items-center justify-between gap-3"><div><p class="text-sm">隐藏两侧翻页按钮</p><p class="text-xs text-muted-foreground">隐藏后拓宽面板内容区，仍可通过底部导航切换面板</p></div><Switch :model-value="settings.prefs.hidePanelArrows" aria-label="隐藏两侧翻页按钮" @update:model-value="v => settings.set('hidePanelArrows', !!v)" /></div>
      <div class="flex items-center justify-between gap-3">
        <div><p class="text-sm">底部切换显示样式</p><p class="text-xs text-muted-foreground">选择面板导航显示为点位或文字</p></div>
        <Select :model-value="settings.prefs.panelIndicatorStyle" @update:model-value="(v) => settings.set('panelIndicatorStyle', v as PanelIndicatorStyle)">
          <SelectTrigger class="w-44" aria-label="底部切换显示样式"><SelectValue /></SelectTrigger>
          <SelectContent><SelectGroup><SelectItem value="dots">点位</SelectItem><SelectItem value="text">文字</SelectItem></SelectGroup></SelectContent>
        </Select>
      </div>
      <div class="flex items-center justify-between gap-3">
        <span class="text-sm">展开收起动画</span>
        <Select :model-value="settings.prefs.animationCurve" @update:model-value="v => settings.set('animationCurve', v as 'smooth' | 'ease-in' | 'ease-out' | 'ease-in-out')">
          <SelectTrigger class="w-44" aria-label="展开收起动画"><SelectValue /></SelectTrigger>
          <SelectContent><SelectGroup><SelectItem value="smooth">顺滑</SelectItem><SelectItem value="ease-in">渐入</SelectItem><SelectItem value="ease-out">渐出</SelectItem><SelectItem value="ease-in-out">渐入渐出</SelectItem></SelectGroup></SelectContent>
        </Select>
      </div>
      <div class="flex items-center justify-between gap-3"><div><p class="text-sm">提醒时摇晃灵岛</p><p class="text-xs text-muted-foreground">番茄专注和久坐提醒时轻微摇晃</p></div><Switch :model-value="settings.prefs.reminderShake" aria-label="提醒时摇晃灵岛" @update:model-value="v => settings.set('reminderShake', !!v)" /></div>
      <div class="flex items-center justify-between gap-3">
        <span class="text-sm">悬停展开延迟</span>
        <Select :model-value="String(settings.prefs.hoverDelay)" :disabled="settings.prefs.expandMode !== 'hover'" @update:model-value="(v) => settings.set('hoverDelay', Number(v))">
          <SelectTrigger class="w-44" aria-label="悬停展开延迟"><SelectValue /></SelectTrigger>
          <SelectContent><SelectGroup><SelectItem v-for="v in [0, 200, 500, 1000]" :key="v" :value="String(v)">{{ v === 0 ? '立即' : `${v} 毫秒` }}</SelectItem></SelectGroup></SelectContent>
        </Select>
      </div>
      <div class="flex items-center justify-between gap-3">
        <span class="text-sm">移出收起延迟</span>
        <Select :model-value="String(settings.prefs.leaveDelay)" @update:model-value="(v) => settings.set('leaveDelay', Number(v))">
          <SelectTrigger class="w-44" aria-label="移出收起延迟"><SelectValue /></SelectTrigger>
          <SelectContent><SelectGroup><SelectItem v-for="v in [0, 200, 500, 1000, 2000]" :key="v" :value="String(v)">{{ v === 0 ? '立即' : `${v} 毫秒` }}</SelectItem></SelectGroup></SelectContent>
        </Select>
      </div>
      <div class="flex items-center justify-between gap-3">
        <div><p class="text-sm">记住上次面板</p><p class="text-xs text-muted-foreground">下次启动时恢复上次查看的面板</p></div>
        <Switch :model-value="settings.prefs.rememberPanel" aria-label="记住上次面板" @update:model-value="(v) => settings.set('rememberPanel', !!v)" />
      </div>
      <div v-for="setting in [{ key: 'maximizedDisplayMode' as const, label: '有窗口最大化时' }, { key: 'fullscreenDisplayMode' as const, label: '有应用处于独占全屏时' }]" :key="setting.key" class="flex flex-col gap-2">
        <span class="text-sm">{{ setting.label }}</span>
        <Tabs :model-value="settings.prefs[setting.key]" @update:model-value="v => settings.set(setting.key, v as WindowDisplayMode)">
          <TabsList :aria-label="setting.label">
            <TabsTrigger v-for="option in [{ value: 'normal', label: '保持原有样式' }, { value: 'indicator', label: '显示为指示条' }, { value: 'hide', label: '隐藏' }]" :key="option.value" :value="option.value">{{ option.label }}</TabsTrigger>
          </TabsList>
        </Tabs>
      </div>
      <p class="text-xs text-muted-foreground">最大化窗口按灵动岛所在显示器检测；独占全屏由 Windows 系统状态识别。</p>
      <div class="flex flex-col gap-2.5 rounded-lg border border-border p-3">
        <p class="text-xs font-semibold">全局快捷键</p>
        <HotkeyField
          label="显示 / 隐藏灵动岛"
          :model-value="settings.prefs.hotkeys.toggle"
          @update="value => settings.set('hotkeys', { ...settings.prefs.hotkeys, toggle: value })"
        />
        <HotkeyField
          label="打开设置窗口"
          :model-value="settings.prefs.hotkeys.settings"
          @update="value => settings.set('hotkeys', { ...settings.prefs.hotkeys, settings: value })"
        />
        <p class="text-xs text-muted-foreground">
          {{ hotkeyStatus === null
            ? '正在读取快捷键状态…'
            : hotkeyStatus.toggle === false
              ? '「显示 / 隐藏」注册失败，快捷键可能被其他程序占用，可换一个组合键。'
              : '组合键需包含 Ctrl / Alt / Win；立即生效，也可从系统托盘操作。' }}
        </p>
      </div>
    </section>
    <section class="flex flex-col gap-3">
      <h3 class="text-sm font-semibold">灵动岛显示位置</h3>

      <div class="flex items-center justify-between gap-3">
        <span class="text-sm">显示器</span>
        <Select :model-value="settings.prefs.showOnAllMonitors ? 'all' : monitors.some(monitor => monitor.id === settings.prefs.monitorName) ? settings.prefs.monitorName : monitors[0]?.id" :disabled="!monitors.length || changingMonitor" @update:model-value="(v) => { if (typeof v === 'string') selectMonitor(v) }">
          <SelectTrigger class="w-44" aria-label="显示器"><SelectValue placeholder="无法读取显示器" /></SelectTrigger>
          <SelectContent><SelectGroup>
            <SelectItem value="all">所有显示器</SelectItem>
            <SelectItem v-for="monitor in monitors" :key="monitor.id" :value="monitor.id">{{ monitor.label }}</SelectItem>
          </SelectGroup></SelectContent>
        </Select>
      </div>
      <p v-if="monitorError" class="text-xs text-destructive">{{ monitorError }}</p>

      <div class="flex items-center justify-between gap-3">
        <span class="text-sm text-muted-foreground">位置异常时</span>
        <Button variant="outline" size="sm" class="shrink-0" :disabled="resettingPosition" aria-label="重置灵动岛位置到主显示器顶部居中" @click="resetPosition">{{ resettingPosition ? '重置中…' : '重置位置' }}</Button>
      </div>
      <p class="text-xs text-muted-foreground">找不到灵动岛或换屏后位置异常时，可重置到主显示器顶部居中；显示器断连或唤醒后位置异常会自动回退主屏。</p>

      <!-- 停靠边 -->
      <div class="flex items-center gap-4">
        <span class="w-20 shrink-0 text-sm text-muted-foreground">停靠</span>
        <Tabs
          :model-value="settings.prefs.islandEdge"
          @update:model-value="(v) => settings.set('islandEdge', v as IslandEdge)"
        >
          <TabsList>
            <TabsTrigger v-for="p in POSITION_OPTIONS" :key="p.value" :value="p.value" class="px-4">
              {{ p.label }}
            </TabsTrigger>
          </TabsList>
        </Tabs>
      </div>

      <div class="flex items-start gap-3">
        <span class="w-20 shrink-0 text-sm text-muted-foreground">{{ isSide ? '垂直位置' : '水平位置' }}</span>
        <div class="flex min-w-0 flex-1 flex-col gap-2">
          <Slider :model-value="[offsetPct]" :max="100" :step="1" :aria-label="isSide ? '垂直位置' : '水平位置'" @update:model-value="(v) => { if (v?.[0] !== undefined) applyOffsetPct(v[0]) }" />
          <div class="flex justify-between">
            <Button v-for="position in [{ pct: 0, label: isSide ? '最上' : '最左' }, { pct: 50, label: '居中' }, { pct: 100, label: isSide ? '最下' : '最右' }]" :key="position.pct" variant="outline" size="sm" :aria-pressed="offsetPct === position.pct" @click="applyOffsetPct(position.pct)">{{ position.label }}</Button>
          </div>
        </div>
      </div>
      <p class="text-xs text-muted-foreground">
        {{ settings.prefs.showOnAllMonitors ? '多屏模式下，每台显示器独立展开，停靠位置在此统一调整。' : '左右停靠时收起为竖向长条，展开面板朝屏幕内侧打开；也可以直接按住灵动岛拖动到目标边吸附。' }}
      </p>

      <!-- 贴边展示 -->
      <div class="flex items-center justify-between rounded-lg border border-border bg-card px-3 py-2.5">
        <div class="flex flex-col">
          <span class="text-sm font-medium">贴边展示</span>
          <span class="text-xs text-muted-foreground">
            {{ settings.prefs.compactStyle === 'notch' ? '刘海样式始终贴合屏幕边缘' : '开启后灵动岛完全贴合屏幕边缘；关闭时与边缘保持 8px 悬浮间距' }}
          </span>
        </div>
        <Switch
          :model-value="settings.prefs.compactStyle === 'notch' || settings.prefs.edgeAttached"
          :disabled="settings.prefs.compactStyle === 'notch'"
          aria-label="贴边展示"
          @update:model-value="(v) => settings.set('edgeAttached', !!v)"
        />
      </div>
    </section>

    <section class="flex flex-col gap-3">
      <h3 class="text-sm font-semibold">系统</h3>
      <div class="flex items-center justify-between rounded-lg border border-border bg-card px-3 py-2.5">
        <div class="flex flex-col">
          <span class="text-sm font-medium">开机自启动</span>
          <span class="text-xs text-muted-foreground">登录 Windows 后自动在托盘启动 Islet 灵岛</span>
        </div>
        <Switch
          :model-value="autoStart"
          :disabled="autoStartBusy"
          aria-label="开机自启动"
          @update:model-value="(v) => setAutoStart(!!v)"
        />
      </div>
    </section>
  </div>
</template>
