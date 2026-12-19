/**
 * 个人年度放假安排（Q-01 未接入官方数据源前的手动维护数据）。
 * 与节日日期（holidays.ts）分开：节日只标记日期，放假/补班完全来自这里。
 */

export interface HolidayPlanEntry {
  id: string
  /** 年份（有效年份才会展示） */
  year: number
  /** 节日或假期名称 */
  name: string
  /** 休息开始日期 YYYY-MM-DD */
  restStart: string
  /** 休息结束日期 YYYY-MM-DD（含当天） */
  restEnd: string
  /** 调休补班日期 YYYY-MM-DD 列表 */
  workdays: string[]
  /** 来源：首期仅支持个人手动维护 */
  source: '个人安排'
  /** 本地最近一次修改时间（毫秒时间戳） */
  updatedAt: number
}

const DATE_RE = /^\d{4}-\d{2}-\d{2}$/

export function isValidDate(value: unknown): value is string {
  if (typeof value !== 'string' || !DATE_RE.test(value)) return false
  const [y, m, d] = value.split('-').map(Number)
  if (!y || !m || !d || m > 12 || d > 31) return false
  const date = new Date(y, m - 1, d)
  return date.getFullYear() === y && date.getMonth() === m - 1 && date.getDate() === d
}

/** 校验起止顺序：start <= end */
export function isValidRange(start: string, end: string): boolean {
  return isValidDate(start) && isValidDate(end) && start <= end
}

/** 展开休息日期范围（含首尾） */
export function expandRestDays(entry: Pick<HolidayPlanEntry, 'restStart' | 'restEnd'>): string[] {
  if (!isValidRange(entry.restStart, entry.restEnd)) return []
  const days: string[] = []
  const cursor = new Date(entry.restStart)
  const end = new Date(entry.restEnd)
  // 区间上限 62 天，防止误填超长区间
  for (let i = 0; i < 62 && cursor <= end; i++) {
    days.push(`${cursor.getFullYear()}-${String(cursor.getMonth() + 1).padStart(2, '0')}-${String(cursor.getDate()).padStart(2, '0')}`)
    cursor.setDate(cursor.getDate() + 1)
  }
  return days
}

/** 解析并校验持久化的个人安排；非法条目剔除，字段修正到合法值 */
export function parseHolidayPlans(raw: unknown): HolidayPlanEntry[] {
  if (!Array.isArray(raw)) return []
  const seen = new Set<string>()
  const list: HolidayPlanEntry[] = []
  for (const item of raw) {
    if (!item || typeof item !== 'object') continue
    const entry = item as Partial<HolidayPlanEntry>
    const year = typeof entry.year === 'number' && Number.isInteger(entry.year) ? entry.year : 0
    const name = typeof entry.name === 'string' ? entry.name.trim() : ''
    if (year < 1970 || year > 2999 || !name) continue
    if (!isValidRange(entry.restStart ?? '', entry.restEnd ?? '')) continue
    // 去重：同一年、同名且休息区间相同的安排视为重复
    const dedupeKey = `${year}|${name}|${entry.restStart}|${entry.restEnd}`
    if (seen.has(dedupeKey)) continue
    seen.add(dedupeKey)
    const workdays = [...new Set((Array.isArray(entry.workdays) ? entry.workdays : []).filter(isValidDate))]
    list.push({
      id: typeof entry.id === 'string' && entry.id ? entry.id : crypto.randomUUID(),
      year,
      name,
      restStart: entry.restStart!,
      restEnd: entry.restEnd!,
      workdays,
      source: '个人安排',
      updatedAt: typeof entry.updatedAt === 'number' && Number.isFinite(entry.updatedAt) ? entry.updatedAt : 0,
    })
  }
  return list.sort((a, b) => a.restStart.localeCompare(b.restStart) || a.name.localeCompare(b.name))
}

export interface PersonalRestInfo {
  name: string
  /** 休息开始日期 */
  date: string
  /** 距开始日天数，0 表示今天开始 */
  days: number
  /** 是否今天在休息区间内 */
  ongoing: boolean
}

/** 日期字符串按本地时区解析（new Date('YYYY-MM-DD') 会按 UTC 解析导致偏移） */
function localDate(date: string): Date {
  const [y, m, d] = date.split('-').map(Number)
  return new Date(y!, (m ?? 1) - 1, d ?? 1)
}

/** 指定日期之后的个人休息安排（含进行中），按开始日期升序 */
export function upcomingPersonalRest(plans: HolidayPlanEntry[], now: Date, count = 3): PersonalRestInfo[] {
  const today = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime()
  const items: PersonalRestInfo[] = []
  for (const plan of plans) {
    if (!isValidRange(plan.restStart, plan.restEnd)) continue
    const start = localDate(plan.restStart)
    const days = Math.round((start.getTime() - today) / 86400000)
    const end = localDate(plan.restEnd).getTime()
    const ongoing = today >= start.getTime() && today <= end
    if (days >= 0 || ongoing) {
      items.push({ name: plan.name, date: plan.restStart, days: Math.max(0, days), ongoing })
    }
  }
  return items
    .sort((a, b) => a.date.localeCompare(b.date))
    .slice(0, count)
}

/** 某个日期是否落在某个个人安排的休息区间内 */
export function restDayOf(plans: HolidayPlanEntry[], date: string): HolidayPlanEntry | null {
  for (const plan of plans) {
    if (isValidRange(plan.restStart, plan.restEnd) && date >= plan.restStart && date <= plan.restEnd) return plan
  }
  return null
}
