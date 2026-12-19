/**
 * 月相计算：以 2000-01-06 18:14 UTC（朔）为历元，按平均朔望月长度线性推算。
 * 线性模型与真实月相最多相差约半天，小组件展示足够。
 */
export const SYNODIC_MONTH_DAYS = 29.530588853

const SYNODIC_MS = SYNODIC_MONTH_DAYS * 86400000
const NEW_MOON_EPOCH_MS = Date.UTC(2000, 0, 6, 18, 14)

export const MOON_PHASE_NAMES = ['新月', '娥眉月', '上弦月', '盈凸月', '满月', '亏凸月', '下弦月', '残月'] as const

export interface MoonPhaseInfo {
  /** 0=新月 1=娥眉月 2=上弦月 3=盈凸月 4=满月 5=亏凸月 6=下弦月 7=残月 */
  index: number
  name: string
  /** 月龄：距上次新月的第几天 */
  ageDays: number
  /** 被照亮的比例 0-1 */
  illumination: number
  /** 距下次满月的天数 */
  daysToFull: number
  /** 距下次新月的天数 */
  daysToNew: number
  /** 终止线形状系数 cos(2π·phase)：1 新月 → -1 满月，用于绘制明暗分界 */
  terminator: number
  /** 是否上半月（亮面在右，北半球视角） */
  waxing: boolean
}

export function moonPhase(date: Date): MoonPhaseInfo {
  const phase = (((date.getTime() - NEW_MOON_EPOCH_MS) % SYNODIC_MS) + SYNODIC_MS) % SYNODIC_MS / SYNODIC_MS
  const index = Math.floor(phase * 8 + 0.5) % 8
  return {
    index,
    name: MOON_PHASE_NAMES[index]!,
    ageDays: phase * SYNODIC_MONTH_DAYS,
    illumination: (1 - Math.cos(2 * Math.PI * phase)) / 2,
    daysToFull: ((0.5 - phase + 1) % 1) * SYNODIC_MONTH_DAYS,
    daysToNew: (1 - phase) * SYNODIC_MONTH_DAYS,
    terminator: Math.cos(2 * Math.PI * phase),
    waxing: phase < 0.5,
  }
}
