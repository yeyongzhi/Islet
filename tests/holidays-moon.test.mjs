import { test } from 'node:test'
import assert from 'node:assert/strict'
import { upcomingHolidays } from '../src/lib/holidays.ts'
import { moonPhase, SYNODIC_MONTH_DAYS } from '../src/lib/moonPhase.ts'

test('节日列表：排序、过滤过去日期、参数按年解析', () => {
  const list = upcomingHolidays(new Date(2026, 11, 11), 5)
  assert.equal(list.length, 5)
  for (let i = 1; i < list.length; i++) assert.ok(list[i - 1].date <= list[i].date)
  assert.ok(list.every(item => item.days >= 0))
  // 2026-12-11 之后最近的节日应是 2027 元旦
  assert.equal(list[0].name, '元旦')
  assert.equal(list[0].date, '2027-01-01')
  assert.equal(list[0].days, 21)
})

test('节日日期：春节/端午/中秋按农历解析', () => {
  const list = upcomingHolidays(new Date(2027, 0, 1), 7)
  const byName = Object.fromEntries(list.map(item => [item.name, item.date]))
  assert.equal(byName['春节'], '2027-02-06')
  assert.equal(byName['清明节'], '2027-04-05')
  assert.equal(byName['端午节'], '2027-06-09')
  assert.equal(byName['中秋节'], '2027-09-15')
})

test('节日列表包含今天（days=0）', () => {
  const list = upcomingHolidays(new Date(2027, 0, 1), 7)
  assert.equal(list[0].name, '元旦')
  assert.equal(list[0].days, 0)
})

test('月相：历元当天为新月，一致性校验', () => {
  const epoch = moonPhase(new Date(Date.UTC(2000, 0, 6, 18, 14)))
  assert.equal(epoch.index, 0)
  assert.equal(epoch.name, '新月')
  assert.ok(Math.abs(epoch.ageDays) < 0.01)
  assert.ok(Math.abs(epoch.illumination) < 0.01)

  const quarter = moonPhase(new Date(Date.UTC(2000, 0, 6, 18, 14) + SYNODIC_MONTH_DAYS / 4 * 86400000))
  assert.ok(Math.abs(quarter.illumination - 0.5) < 1e-6)
  assert.equal(quarter.waxing, true)
  assert.ok(Math.abs(quarter.daysToFull - SYNODIC_MONTH_DAYS / 4) < 1e-6)
  assert.ok(Math.abs(quarter.daysToNew - SYNODIC_MONTH_DAYS * 3 / 4) < 1e-6)
  assert.ok(Math.abs(quarter.daysToNew + quarter.daysToFull - SYNODIC_MONTH_DAYS) < 1e-6)

  const full = moonPhase(new Date(Date.UTC(2000, 0, 6, 18, 14) + SYNODIC_MONTH_DAYS / 2 * 86400000))
  assert.equal(full.index, 4)
  assert.equal(full.name, '满月')
  assert.ok(full.illumination > 0.99999)
  assert.ok(full.daysToFull < 1e-6)
  assert.ok(Math.abs(full.daysToNew - SYNODIC_MONTH_DAYS / 2) < 1e-6)

  const any = moonPhase(new Date())
  assert.ok(any.ageDays >= 0 && any.ageDays <= SYNODIC_MONTH_DAYS)
  assert.ok(any.illumination >= 0 && any.illumination <= 1)
  assert.ok(['新月', '娥眉月', '上弦月', '盈凸月', '满月', '亏凸月', '下弦月', '残月'].includes(any.name))
})
