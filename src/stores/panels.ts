import {
  BatteryCharging,
  Briefcase,
  Calculator,
  Globe2,
  TextQuote,
  TimerReset,
  QrCode,
  BellRing,
  SlidersHorizontal,
  CalendarDays,
  CalendarX2,
  ClipboardList,
  Clock,
  CloudSun,
  Cpu,
  Droplets,
  FolderInput,
  HardDrive,
  Images,
  Eye,
  Music,
  Rocket,
  Ruler,
  Timer,
  Toilet,
  TrendingUp,
  Volume2,
  Wifi,
} from 'lucide-vue-next'
import type { Component } from 'vue'
import { computed, ref, watch } from 'vue'
import { acceptHMRUpdate, defineStore } from 'pinia'
import { useSettingsStore } from '@/stores/settings'

export type PanelId =
  | 'calendar'
  | 'clock'
  | 'progress'
  | 'countdown'
  | 'weather'
  | 'monitor'
  | 'netspeed'
  | 'disks'
  | 'sysinfo'
  | 'music'
  | 'pomodoro'
  | 'clipboard'
  | 'transfer'
  | 'quickstart'
  | 'offwork'
  | 'sedentary'
  | 'water'
  | 'toilet'
  | 'eyecare'
  | 'gallery'
  | 'timer'
  | 'volume'
  | 'power'
  | 'units'
  | 'calculator'
  | 'worldClock'
  | 'snippets'
  | 'stopwatch'
  | 'qrCode'
  | 'notificationHistory'
  | 'windowsControls'

export type PanelCategory = '信息' | '工具' | '健康'

export interface PanelMeta {
  id: PanelId
  label: string
  icon: Component
  category: PanelCategory
  desc: string
}

export type PanelOptionValue = boolean | string

export interface PanelOptionDef {
  key: string
  label: string
  type: 'switch' | 'select' | 'date'
  /** switch → boolean；select/date → string */
  default: PanelOptionValue
  /** select 的候选项 */
  options?: { value: string; label: string }[]
}

export const PANEL_CATEGORY_ORDER: PanelCategory[] = ['信息', '工具', '健康']

export const PANELS: PanelMeta[] = [
  { id: 'calendar', label: '天气日历', icon: CalendarDays, category: '信息', desc: '当月日历与天气概要' },
  { id: 'clock', label: '日期时间', icon: Clock, category: '信息', desc: '日期、星期与时间，支持秒与 12/24 小时制' },
  { id: 'progress', label: '时间进度', icon: TrendingUp, category: '信息', desc: '今天/本周/本月/本年的进度' },
  { id: 'countdown', label: '倒数日', icon: CalendarX2, category: '信息', desc: '距离纪念日/deadline 还有几天' },
  { id: 'weather', label: '天气', icon: CloudSun, category: '信息', desc: '当前天气与未来几天预报' },
  { id: 'monitor', label: '系统监控', icon: Cpu, category: '信息', desc: 'CPU 与内存占用' },
  { id: 'netspeed', label: '网络连接', icon: Wifi, category: '信息', desc: '网络连接状态与实时上传、下载速度' },
  { id: 'disks', label: '磁盘占用', icon: HardDrive, category: '信息', desc: '各磁盘剩余空间进度条' },
  { id: 'music', label: '音乐', icon: Music, category: '工具', desc: '系统播放器控制与进度' },
  { id: 'pomodoro', label: '番茄专注', icon: Timer, category: '工具', desc: '专注与休息计时' },
  { id: 'clipboard', label: '剪贴板', icon: ClipboardList, category: '工具', desc: '复制历史暂存' },
  { id: 'transfer', label: '中转站', icon: FolderInput, category: '工具', desc: '文件暂存与拖出使用' },
  { id: 'gallery', label: '相册', icon: Images, category: '工具', desc: '浏览本机图片' },
  { id: 'quickstart', label: '快速启动', icon: Rocket, category: '工具', desc: '常用应用/网址一键打开' },
  { id: 'units', label: '单位换算', icon: Ruler, category: '工具', desc: '长度、重量、温度等常用单位换算' },
  { id: 'calculator', label: '计算器', icon: Calculator, category: '工具', desc: '加减乘除，支持小数和键盘输入' },
  { id: 'worldClock', label: '世界时钟', icon: Globe2, category: '工具', desc: '多个城市的实时时间、时差与跨日状态' },
  { id: 'snippets', label: '快捷文本', icon: TextQuote, category: '工具', desc: '保存并复制常用文本' },
  { id: 'stopwatch', label: '秒表', icon: TimerReset, category: '工具', desc: '正向计时、暂停与分段' },
  { id: 'qrCode', label: '二维码', icon: QrCode, category: '工具', desc: '在本机将链接或文字生成二维码' },
  { id: 'notificationHistory', label: '通知回顾', icon: BellRing, category: '工具', desc: '查看最近显示的灵岛通知' },
  { id: 'windowsControls', label: '快捷控制', icon: SlidersHorizontal, category: '工具', desc: '锁屏并打开常用 Windows 设置' },
  { id: 'offwork', label: '下班倒计时', icon: Briefcase, category: '工具', desc: '下班/发薪日/工龄，可自定义' },
  { id: 'sysinfo', label: '系统信息', icon: Cpu, category: '工具', desc: '开机时长与电池状态' },
  { id: 'timer', label: '倒计时器', icon: Timer, category: '工具', desc: '自定义计时、暂停与结束提醒' },
  { id: 'volume', label: '音量控制', icon: Volume2, category: '工具', desc: '调节系统默认输出设备音量' },
  { id: 'power', label: '电池与电源', icon: BatteryCharging, category: '信息', desc: '电池、电源及节电状态' },
  { id: 'sedentary', label: '久坐提醒', icon: Timer, category: '工具', desc: '定时提醒起身活动，可自定义间隔' },
  { id: 'water', label: '喝水', icon: Droplets, category: '健康', desc: '每日喝水计数与目标' },
  { id: 'toilet', label: '上厕所', icon: Toilet, category: '健康', desc: '小手大手计数' },
  { id: 'eyecare', label: '护眼提醒', icon: Eye, category: '健康', desc: '20-20-20 法则定时提醒' },
]

const TIME_OPTIONS = Array.from({ length: 49 }, (_, slot) => {
  const hours = String(Math.floor(slot / 2)).padStart(2, '0')
  const time = `${hours}:${slot % 2 === 0 ? '00' : '30'}`
  return { value: time, label: time }
})

const MINUTE_OPTIONS = (minutes: number[]) =>
  minutes.map((m) => ({ value: String(m), label: `${m} 分钟` }))

/** 各面板的独立设置项（无设置项的面板为空数组） */
export const PANEL_OPTIONS: Record<PanelId, PanelOptionDef[]> = {
  calendar: [],
  clock: [
    { key: 'hour24', label: '24 小时制', type: 'switch', default: true },
  ],
  progress: [
    { key: 'showYear', label: '显示全年进度', type: 'switch', default: true },
  ],
  countdown: [],
  weather: [{ key: 'cacheMinutes', label: '天气缓存时间', type: 'select', default: '10', options: MINUTE_OPTIONS([5, 10, 15, 30, 60]) }],
  monitor: [],
  netspeed: [],
  disks: [],
  sysinfo: [],
  music: [],
  pomodoro: [],
  clipboard: [],
  transfer: [],
  quickstart: [],
  units: [],
  calculator: [],
  worldClock: [],
  snippets: [],
  stopwatch: [],
  qrCode: [],
  notificationHistory: [],
  windowsControls: [],
  gallery: [],
  timer: [],
  volume: [],
  power: [],
  offwork: [
    { key: 'startTime', label: '上班时间', type: 'select', default: '09:00', options: TIME_OPTIONS },
    { key: 'endTime', label: '下班时间', type: 'select', default: '18:00', options: TIME_OPTIONS },
    { key: 'payday', label: '发薪日（每月几号）', type: 'select', default: '10', options: Array.from({ length: 28 }, (_, i) => ({ value: String(i + 1), label: `${i + 1} 号` })) },
    { key: 'joinDate', label: '入职日期（算工龄）', type: 'date', default: '' },
    { key: 'workMode', label: '工作模式', type: 'select', default: 'double', options: [{ value: 'double', label: '双休' }, { value: 'single', label: '单休' }, { value: 'alternate', label: '大小周' }, { value: 'custom', label: '自定义' }] },
    { key: 'alternateBase', label: '大小周基准（2026-11-23 当周）', type: 'select', default: 'double', options: [{ value: 'double', label: '双休' }, { value: 'single', label: '单休' }] },
    { key: 'rest1', label: '周一休息', type: 'switch', default: false },
    { key: 'rest2', label: '周二休息', type: 'switch', default: false },
    { key: 'rest3', label: '周三休息', type: 'switch', default: false },
    { key: 'rest4', label: '周四休息', type: 'switch', default: false },
    { key: 'rest5', label: '周五休息', type: 'switch', default: false },
    { key: 'rest6', label: '周六休息', type: 'switch', default: true },
    { key: 'rest0', label: '周日休息', type: 'switch', default: true },

  ],
  sedentary: [
    { key: 'intervalMin', label: '提醒间隔', type: 'select', default: '60', options: MINUTE_OPTIONS([30, 45, 60, 90, 120]) },
  ],
  water: [{ key: 'intervalMin', label: '喝水提醒间隔', type: 'select', default: '60', options: MINUTE_OPTIONS([30, 45, 60, 90, 120]) }],
  toilet: [],
  eyecare: [
    { key: 'intervalMin', label: '提醒间隔', type: 'select', default: '20', options: MINUTE_OPTIONS([20, 30, 40]) },
  ],
}

export const usePanelsStore = defineStore('panels', () => {
  const settings = useSettingsStore()
  const activeId = ref<PanelId>('calendar')

  /** 可见面板：按用户排序，剔除已关闭的面板 */
  const visiblePanels = computed(() => {
    const order = settings.prefs.panelOrder
    const disabled = new Set(settings.prefs.disabledPanels)
    const favorites = new Set(settings.prefs.favoritePanels)
    return PANELS.filter((p) => !disabled.has(p.id)).sort(
      (a, b) => Number(favorites.has(b.id)) - Number(favorites.has(a.id)) || order.indexOf(a.id) - order.indexOf(b.id),
    )
  })

  const index = computed(() => visiblePanels.value.findIndex((p) => p.id === activeId.value))

  function next() {
    const list = visiblePanels.value
    if (list.length === 0) return
    select(list[(index.value + 1) % list.length]!.id)
  }

  function prev() {
    const list = visiblePanels.value
    if (list.length === 0) return
    select(list[(index.value + list.length - 1) % list.length]!.id)
  }

  function select(id: PanelId) {
    activeId.value = id
    if (settings.prefs.rememberPanel) settings.set('lastPanel', id)
  }

  watch(() => settings.loaded, (loaded) => {
    if (loaded && settings.prefs.rememberPanel && visiblePanels.value.some((p) => p.id === settings.prefs.lastPanel)) activeId.value = settings.prefs.lastPanel
  }, { immediate: true })

  // 当前面板被关闭或顺序调整导致不可见时，回落到第一个可见面板
  watch(visiblePanels, (list) => {
    if (!list.some((p) => p.id === activeId.value)) {
      activeId.value = list[0]?.id ?? 'calendar'
    }
  }, { immediate: true, flush: 'sync' })

  return { activeId, visiblePanels, index, next, prev, select }
})

if (import.meta.hot) {
  import.meta.hot.accept(acceptHMRUpdate(usePanelsStore, import.meta.hot))
}
