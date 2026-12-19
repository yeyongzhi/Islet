<script lang="ts" setup>
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { computed, ref, watch } from 'vue'
import { CalendarPlus, Trash2 } from 'lucide-vue-next'
import type { DateValue } from 'reka-ui'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Badge } from '@/components/ui/badge'
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle, DialogTrigger } from '@/components/ui/dialog'
import { Calendar } from '@/components/ui/calendar'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { Select, SelectContent, SelectGroup, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { AlertDialog, AlertDialogAction, AlertDialogCancel, AlertDialogContent, AlertDialogDescription, AlertDialogFooter, AlertDialogHeader, AlertDialogTitle, AlertDialogTrigger } from '@/components/ui/alert-dialog'
import { isValidRange } from '@/lib/holidayPlan'
import { useHolidayPlanStore } from '@/stores/holidayPlan'

const holidayPlan = useHolidayPlanStore()
holidayPlan.load()

const dialogOpen = ref(false)
const nameDraft = ref('')
const year = ref<string>(String(new Date().getFullYear()))
const restStart = ref<DateValue | null>(null)
const restEnd = ref<DateValue | null>(null)
const workdayDraft = ref<DateValue | null>(null)
const workdays = ref<string[]>([])
const rangeError = ref('')

const yearOptions = computed(() => {
  const current = new Date().getFullYear()
  return [current, current + 1].map(String)
})

function valueToText(value: { year: number; month: number; day: number } | null): string {
  return value ? `${value.year}-${String(value.month).padStart(2, '0')}-${String(value.day).padStart(2, '0')}` : ''
}
/** Calendar 双向绑定中转（规避 reka-ui 与 @internationalized/date 的类型重复声明问题） */
const startText = computed(() => valueToText(restStart.value))
const endText = computed(() => valueToText(restEnd.value))
const workdayText = computed(() => valueToText(workdayDraft.value))
const startModel = computed({
  get: () => restStart.value as never,
  set: (v: never) => { restStart.value = v as DateValue | null },
})
const endModel = computed({
  get: () => restEnd.value as never,
  set: (v: never) => { restEnd.value = v as DateValue | null },
})
const workdayModel = computed({
  get: () => workdayDraft.value as never,
  set: (v: never) => { workdayDraft.value = v as DateValue | null },
})

// 起止与重复日期校验
watch([startText, endText], () => {
  rangeError.value = startText.value && endText.value && !isValidRange(startText.value, endText.value)
    ? '休息开始日期需早于或等于结束日期'
    : ''
})

function startAdd() {
  nameDraft.value = ''
  year.value = String(new Date().getFullYear())
  restStart.value = null
  restEnd.value = null
  workdayDraft.value = null
  workdays.value = []
  rangeError.value = ''
  dialogOpen.value = true
}

function addWorkday() {
  const date = workdayText.value
  if (!date) return
  if (!workdays.value.includes(date)) workdays.value = [...workdays.value, date].sort()
  workdayDraft.value = null
}
function removeWorkday(date: string) {
  workdays.value = workdays.value.filter((item) => item !== date)
}

function submit() {
  const name = nameDraft.value.trim()
  if (!name || !startText.value || !endText.value || rangeError.value || !holidayPlan.data) return
  holidayPlan.add({
    year: Number(year.value),
    name,
    restStart: startText.value,
    restEnd: endText.value,
    workdays: [...workdays.value],
  })
  dialogOpen.value = false
}
const canSubmit = computed(() => !!nameDraft.value.trim() && !!startText.value && !!endText.value && !rangeError.value)
</script>

<template>
  <div class="flex flex-col gap-3">
    <p v-if="holidayPlan.error" class="text-xs text-destructive">{{ holidayPlan.error }}</p>
    <p class="text-xs text-muted-foreground">
      官方年度放假安排未接入（数据来源待确认）；这里维护的是「个人安排」，假期面板会与节日日期分开标注。
    </p>
    <Dialog v-model:open="dialogOpen">
      <DialogTrigger as-child><Button variant="outline" class="w-full" @click="startAdd"><CalendarPlus class="size-4" />添加个人安排</Button></DialogTrigger>
      <DialogContent class="sm:max-w-md">
        <DialogHeader><DialogTitle>添加个人放假安排</DialogTitle><DialogDescription>标记某年某节日的休息与补班日期，仅在本机展示。</DialogDescription></DialogHeader>
        <div class="flex flex-col gap-4">
          <div class="flex flex-col gap-2"><Label for="holiday-name">名称</Label><Input id="holiday-name" v-model="nameDraft" placeholder="如：春节" /></div>
          <div class="flex flex-col gap-2"><Label>年份</Label>
            <Select v-model="year">
              <SelectTrigger class="w-full" aria-label="安排年份"><SelectValue /></SelectTrigger>
              <SelectContent><SelectGroup><SelectItem v-for="y in yearOptions" :key="y" :value="y">{{ y }} 年</SelectItem></SelectGroup></SelectContent>
            </Select>
          </div>
          <div class="grid grid-cols-2 gap-3">
            <div class="flex flex-col gap-2"><Label>休息开始</Label>
              <Popover><PopoverTrigger as-child><Button variant="outline" class="w-full justify-start font-normal" :class="{ 'text-muted-foreground': !restStart }">{{ startText || '选择日期' }}</Button></PopoverTrigger>
              <PopoverContent align="start" class="w-auto p-2"><Calendar v-model="startModel" locale="zh-CN" /></PopoverContent></Popover>
            </div>
            <div class="flex flex-col gap-2"><Label>休息结束</Label>
              <Popover><PopoverTrigger as-child><Button variant="outline" class="w-full justify-start font-normal" :class="{ 'text-muted-foreground': !restEnd }">{{ endText || '选择日期' }}</Button></PopoverTrigger>
              <PopoverContent align="start" class="w-auto p-2"><Calendar v-model="endModel" locale="zh-CN" /></PopoverContent></Popover>
            </div>
          </div>
          <p v-if="rangeError" class="text-xs text-destructive" role="status">{{ rangeError }}</p>
          <div class="flex flex-col gap-2">
            <Label>调休补班日期（可选）</Label>
            <div class="flex items-center gap-2">
              <Popover><PopoverTrigger as-child><Button variant="outline" class="min-w-0 flex-1 justify-start font-normal" :class="{ 'text-muted-foreground': !workdayDraft }">{{ workdayText || '选择补班日期' }}</Button></PopoverTrigger>
              <PopoverContent align="start" class="w-auto p-2"><Calendar v-model="workdayModel" locale="zh-CN" /></PopoverContent></Popover>
              <Button variant="secondary" size="sm" :disabled="!workdayDraft" @click="addWorkday">添加</Button>
            </div>
            <div v-if="workdays.length" class="flex flex-wrap gap-1.5">
              <Badge v-for="date in workdays" :key="date" variant="secondary" class="gap-1 tabular-nums">
                {{ date }}
                <button type="button" class="ml-0.5 rounded-full hover:bg-muted-foreground/20" :aria-label="`移除补班日期 ${date}`" @click="removeWorkday(date)">×</button>
              </Badge>
            </div>
          </div>
        </div>
        <DialogFooter><Button variant="outline" @click="dialogOpen = false">取消</Button><Button :disabled="!canSubmit" @click="submit">添加</Button></DialogFooter>
      </DialogContent>
    </Dialog>

    <!-- 已有安排列表：删除须确认 -->
    <div class="flex flex-col gap-1.5">
      <div v-for="entry in holidayPlan.data ?? []" :key="entry.id" class="flex items-center gap-2 rounded-lg border border-border px-3 py-2">
        <div class="min-w-0 flex-1">
          <p class="flex items-center gap-1.5 truncate text-sm font-medium">{{ entry.name }}<Badge variant="secondary" class="text-[10px]">个人安排</Badge></p>
          <p class="truncate text-xs text-muted-foreground tabular-nums">
            {{ entry.year }} 年 · 休息 {{ entry.restStart }} ~ {{ entry.restEnd }}<span v-if="entry.workdays.length"> · 补班 {{ entry.workdays.join('、') }}</span>
          </p>
        </div>
        <AlertDialog>
          <Tooltip><TooltipTrigger as-child><AlertDialogTrigger as-child><Button variant="ghost" size="icon" class="size-7 shrink-0 text-destructive hover:bg-destructive/10 hover:text-destructive" :aria-label="`删除 ${entry.name} 的个人安排`"><Trash2 class="size-4" /></Button></AlertDialogTrigger></TooltipTrigger><TooltipContent>删除这条安排</TooltipContent></Tooltip>
          <AlertDialogContent><AlertDialogHeader><AlertDialogTitle>删除 {{ entry.name }} 的个人安排？</AlertDialogTitle><AlertDialogDescription>删除后假期面板不再显示这条休息与补班日期。</AlertDialogDescription></AlertDialogHeader><AlertDialogFooter><AlertDialogCancel>取消</AlertDialogCancel><AlertDialogAction class="bg-destructive text-destructive-foreground" @click="holidayPlan.remove(entry.id)">删除</AlertDialogAction></AlertDialogFooter></AlertDialogContent>
        </AlertDialog>
      </div>
      <p v-if="!holidayPlan.data?.length" class="py-2 text-center text-xs text-muted-foreground">
        还没有个人安排，假期面板仅展示节日日期
      </p>
    </div>
  </div>
</template>
