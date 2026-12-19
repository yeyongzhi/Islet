import { test } from 'node:test'
import assert from 'node:assert/strict'
import { formatShiftCountdown, formatOffworkCountdown, shiftProgress, shiftWindow, toMinutes } from '../src/lib/offworkCountdown.ts'
import { expandRestDays, isValidRange, parseHolidayPlans, restDayOf, upcomingPersonalRest } from '../src/lib/holidayPlan.ts'

/** 2026-12-19 是周六；辅助构造本地时间 */
const d = (day, h, m = 0) => new Date(2026, 11, day, h, m, 0)

test('班次窗口：白天班 09:00–18:00 的班前/班中/结束后', () => {
  const before = shiftWindow(d(19, 7), '09:00', '18:00', false)
  assert.equal(before.phase, 'before')
  assert.equal(before.shiftDate.getDate(), 19)

  const during = shiftWindow(d(19, 12), '09:00', '18:00', false)
  assert.equal(during.phase, 'during')
  assert.equal(during.start.getHours(), 9)
  assert.equal(during.end.getHours(), 18)
  // 班中进度钳制在 0–100
  assert.equal(shiftProgress(d(19, 12), during), ((12 - 9) / 9) * 100)
  assert.equal(shiftProgress(d(19, 7), during), 0)
  assert.equal(shiftProgress(d(19, 20), during), 100)

  const after = shiftWindow(d(19, 20), '09:00', '18:00', false)
  assert.equal(after.phase, 'after')
})

test('班次窗口：夜班 22:00–次日 06:00 午夜后归属上一开始日', () => {
  // 23:00 属于当天开始的班次
  const evening = shiftWindow(d(19, 23), '22:00', '06:00', true)
  assert.equal(evening.phase, 'during')
  assert.equal(evening.shiftDate.getDate(), 19)
  assert.equal(evening.end.getDate(), 20)
  assert.equal(evening.end.getHours(), 6)

  // 凌晨 01:00 仍归属昨天开始的班次
  const midnight = shiftWindow(d(20, 1), '22:00', '06:00', true)
  assert.equal(midnight.phase, 'during')
  assert.equal(midnight.shiftDate.getDate(), 19)
  assert.equal(midnight.end.getDate(), 20)

  // 07:00 已下班，下一班在今晚（班前）
  const morning = shiftWindow(d(20, 7), '22:00', '06:00', true)
  assert.equal(morning.phase, 'before')
  assert.equal(morning.start.getDate(), 20)
})

test('班次窗口：未开启次日开关时保留旧语义', () => {
  // 22:00–06:00 无次日开关：同一天内 end < start，18 点已过下班点 → 已下班
  const legacy = shiftWindow(d(19, 23), '22:00', '06:00', false)
  assert.equal(legacy.phase, 'after')
})

test('班次倒计时：班中距下班、班前距上班、结束后固定文案；不可为负', () => {
  const during = shiftWindow(d(19, 17, 30), '09:00', '18:00', false)
  assert.equal(formatShiftCountdown(d(19, 17, 30), during), '00:30:00')
  const before = shiftWindow(d(19, 8, 45), '09:00', '18:00', false)
  assert.equal(formatShiftCountdown(d(19, 8, 45), before), '00:15:00')
  const after = shiftWindow(d(19, 19), '09:00', '18:00', false)
  assert.equal(formatShiftCountdown(d(19, 19), after), '已下班 🎉')
})

test('上下班相同时间不按 24 小时解释', () => {
  const same = shiftWindow(d(19, 12), '09:00', '09:00', true)
  assert.equal(same.invalidSameTime, true)
  assert.equal(shiftProgress(d(19, 12), same), null)
  // 旧的同日接口同样不受影响
  assert.equal(formatOffworkCountdown(d(19, 9), '09:00'), '已下班 🎉')
})

test('旧版同日下班倒计时保持原有行为', () => {
  assert.equal(formatOffworkCountdown(d(19, 17, 30), '18:00'), '00:30:00')
  assert.equal(formatOffworkCountdown(d(19, 18, 0, 1), '18:00'), '已下班 🎉')
  assert.equal(toMinutes('09:30'), 570)
})

test('个人安排：日期校验与区间展开', () => {
  assert.equal(isValidRange('2027-01-01', '2027-01-03'), true)
  assert.equal(isValidRange('2027-01-03', '2027-01-01'), false)
  assert.equal(isValidRange('2027-02-30', '2027-03-01'), false)
  assert.deepEqual(
    expandRestDays({ restStart: '2027-02-27', restEnd: '2027-03-02' }),
    ['2027-02-27', '2027-02-28', '2027-03-01', '2027-03-02'],
  )
  assert.deepEqual(expandRestDays({ restStart: '2027-01-03', restEnd: '2027-01-01' }), [])
})

test('个人安排：解析剔除非法条目并去重排序', () => {
  const plans = parseHolidayPlans([
    { id: 'a', year: 2027, name: '春节', restStart: '2027-02-06', restEnd: '2027-02-12', workdays: ['2027-02-14', '2027-02-14', 'bad-date'] },
    { id: 'b', year: 2027, name: '春节', restStart: '2027-02-06', restEnd: '2027-02-12' },
    { year: 2027, name: '', restStart: '2027-01-01', restEnd: '2027-01-02' },
    { year: 2027, name: '倒置区间', restStart: '2027-01-03', restEnd: '2027-01-01' },
    'not-an-object',
  ])
  assert.equal(plans.length, 1)
  assert.equal(plans[0].name, '春节')
  assert.deepEqual(plans[0].workdays, ['2027-02-14'])
  assert.equal(plans[0].source, '个人安排')
})

test('个人安排：临近列表与休息日归属', () => {
  const plans = parseHolidayPlans([
    { id: 'a', year: 2026, name: '元旦', restStart: '2026-12-31', restEnd: '2027-01-02' },
    { id: 'b', year: 2027, name: '春节', restStart: '2027-02-06', restEnd: '2027-02-12' },
  ])
  const now = new Date(2026, 11, 28)
  const upcoming = upcomingPersonalRest(plans, now, 3)
  assert.equal(upcoming.length, 2)
  assert.equal(upcoming[0].name, '元旦')
  assert.equal(upcoming[0].days, 3)
  assert.equal(restDayOf(plans, '2026-12-31')?.name, '元旦')
  assert.equal(restDayOf(plans, '2026-12-28'), null)
  // 今天在区间内：进行中
  const today = new Date(2026, 11, 31)
  assert.equal(upcomingPersonalRest(plans, today, 3)[0].ongoing, true)
})
