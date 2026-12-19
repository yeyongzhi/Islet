import { defineStore } from 'pinia'
import { parseHolidayPlans, type HolidayPlanEntry } from '@/lib/holidayPlan'
import { usePanelData } from '@/stores/panelData'

/** 个人年度放假安排（存 data/panels/holiday-plan.json），与节日日期分开维护 */
export const useHolidayPlanStore = defineStore('holidayPlan', () => {
  const { data, error, load, persist } = usePanelData<HolidayPlanEntry[]>('holiday-plan', parseHolidayPlans)

  function add(entry: Omit<HolidayPlanEntry, 'id' | 'source' | 'updatedAt'>) {
    if (!data.value) return
    data.value = [...data.value, { ...entry, id: crypto.randomUUID(), source: '个人安排', updatedAt: Date.now() }]
    persist()
  }

  function remove(id: string) {
    if (!data.value) return
    data.value = data.value.filter((item) => item.id !== id)
    persist()
  }

  return { data, error, load, add, remove }
})
