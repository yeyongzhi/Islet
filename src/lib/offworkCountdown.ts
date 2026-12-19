/**
 * 下班倒计时与班次窗口计算。
 * 相同日期的班次沿用旧语义；勾选「下班时间为次日」后按跨午夜班次计算，
 * 夜班在午夜后仍归属于上一开始日（休息日判断也按班次开始日）。
 */

export type ShiftPhase = 'before' | 'during' | 'after'

export interface ShiftWindow {
  start: Date
  end: Date
  /** 班次归属日期（跨午夜班次为开始日） */
  shiftDate: Date
  phase: ShiftPhase
  /** 上下班时间相同：不按 24 小时解释，需用户调整 */
  invalidSameTime: boolean
}

export function toMinutes(time: string): number {
  const [h, m] = time.split(':').map(Number)
  return (h ?? 0) * 60 + (m ?? 0)
}

function atTime(base: Date, dayOffset: number, minutes: number): Date {
  return new Date(base.getFullYear(), base.getMonth(), base.getDate() + dayOffset, Math.floor(minutes / 60), minutes % 60, 0, 0)
}

/** 当前时刻相关的班次窗口；跨午夜班次优先匹配昨天开始的班次 */
export function shiftWindow(now: Date, startTime: string, endTime: string, nextDay: boolean): ShiftWindow {
  const startMinutes = toMinutes(startTime)
  const endMinutes = toMinutes(endTime)
  const invalidSameTime = startMinutes === endMinutes
  // 跨午夜班次可能仍处于昨夜班次中（如 22:00–次日 06:00，凌晨 01:00 归属昨天）
  for (const dayOffset of nextDay ? [-1, 0] : [0]) {
    const shiftDate = new Date(now.getFullYear(), now.getMonth(), now.getDate() + dayOffset)
    const start = atTime(shiftDate, 0, startMinutes)
    const end = atTime(shiftDate, nextDay ? 1 : 0, endMinutes)
    if (now >= start && now <= end) return { start, end, shiftDate, phase: 'during', invalidSameTime }
  }
  const shiftDate = new Date(now.getFullYear(), now.getMonth(), now.getDate())
  const start = atTime(shiftDate, 0, startMinutes)
  const end = atTime(shiftDate, nextDay ? 1 : 0, endMinutes)
  return { start, end, shiftDate, phase: now < start ? 'before' : 'after', invalidSameTime }
}

/** 班内进度 0–100；不在班内或班次无效时为 null */
export function shiftProgress(now: Date, window: ShiftWindow): number | null {
  if (window.phase !== 'during' || window.invalidSameTime) return null
  const span = Math.max(1, window.end.getTime() - window.start.getTime())
  const value = ((now.getTime() - window.start.getTime()) / span) * 100
  return Math.min(100, Math.max(0, value))
}

/** 返回当日下班倒计时；使用向上取整，避免提前显示已到零秒。 */
export function formatOffworkCountdown(now: Date, endTime: string): string {
  const end = atTime(now, 0, toMinutes(endTime))
  const diff = end.getTime() - now.getTime()
  if (diff <= 0) return '已下班 🎉'
  return formatDurationSeconds(Math.ceil(diff / 1000))
}

/** 班次倒计时：班中距下班、班前距上班、结束后固定文案 */
export function formatShiftCountdown(now: Date, window: ShiftWindow): string {
  if (window.phase === 'after') return '已下班 🎉'
  const target = window.phase === 'during' ? window.end : window.start
  const diff = Math.max(0, target.getTime() - now.getTime())
  return formatDurationSeconds(Math.ceil(diff / 1000))
}

function formatDurationSeconds(seconds: number): string {
  return [Math.floor(seconds / 3600), Math.floor(seconds % 3600 / 60), seconds % 60]
    .map(value => String(value).padStart(2, '0')).join(':')
}
