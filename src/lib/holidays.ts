import { Lunar, Solar } from 'lunar-typescript'

export interface HolidayInfo {
  name: string
  /** YYYY-MM-DD */
  date: string
  /** 距今天的天数，0 表示今天 */
  days: number
}

function startOfDay(date: Date): number {
  return new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime()
}

function solarDate(solar: Solar): Date {
  return new Date(solar.getYear(), solar.getMonth() - 1, solar.getDay())
}

/** 清明为节气，日期在 4 月 4-6 日间浮动，逐日探测 */
function findQingming(year: number): Solar {
  for (let day = 1; day <= 10; day++) {
    const solar = Solar.fromYmd(year, 4, day)
    if (solar.getLunar().getJieQi() === '清明') return solar
  }
  return Solar.fromYmd(year, 4, 5)
}

/**
 * 未来法定节日列表（按日期升序，含今天）。
 * 节日当天计算精确（农历/节气）；放假与调休安排每年由国务院公告，此处不做推算。
 */
export function upcomingHolidays(now = new Date(), count = 5): HolidayInfo[] {
  const list: { name: string; solar: Solar }[] = []
  for (const year of [now.getFullYear(), now.getFullYear() + 1]) {
    list.push({ name: '元旦', solar: Solar.fromYmd(year, 1, 1) })
    list.push({ name: '春节', solar: Lunar.fromYmd(year, 1, 1).getSolar() })
    list.push({ name: '清明节', solar: findQingming(year) })
    list.push({ name: '劳动节', solar: Solar.fromYmd(year, 5, 1) })
    list.push({ name: '端午节', solar: Lunar.fromYmd(year, 5, 5).getSolar() })
    list.push({ name: '中秋节', solar: Lunar.fromYmd(year, 8, 15).getSolar() })
    list.push({ name: '国庆节', solar: Solar.fromYmd(year, 10, 1) })
  }
  const today = startOfDay(now)
  return list
    .map(({ name, solar }) => ({
      name,
      date: solar.toYmd(),
      days: Math.round((solarDate(solar).getTime() - today) / 86400000),
    }))
    .filter((item) => item.days >= 0)
    .sort((a, b) => a.date.localeCompare(b.date))
    .slice(0, count)
}
