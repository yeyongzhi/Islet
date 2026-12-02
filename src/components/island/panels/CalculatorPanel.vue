<script setup lang="ts">
import { computed, ref } from 'vue'
import { Delete } from 'lucide-vue-next'
import { Button } from '@/components/ui/button'
import { Card } from '@/components/ui/card'

const operators = {
  '+': { label: '+', name: '加', calculate: (left: number, right: number) => left + right },
  '-': { label: '−', name: '减', calculate: (left: number, right: number) => left - right },
  '*': { label: '×', name: '乘', calculate: (left: number, right: number) => left * right },
  '/': { label: '÷', name: '除', calculate: (left: number, right: number) => left / right },
}
type Operator = keyof typeof operators

const keys = [
  'Escape', 'Backspace', '±', '/',
  '7', '8', '9', '*',
  '4', '5', '6', '-',
  '1', '2', '3', '+',
  '0', '.', '=',
]
const labels: Record<string, string> = { Escape: 'AC' }
const keyNames: Record<string, string> = { Escape: '清空', Backspace: '退格', '±': '切换正负', '.': '小数点', '=': '等于' }

const entry = ref('0')
const pending = ref<{ value: number; operator: Operator } | null>(null)
const replaceEntry = ref(true)
const error = ref('')
const expression = computed(() => pending.value && `${pending.value.value} ${operators[pending.value.operator].label}`)

function isOperator(key: string): key is Operator {
  return Object.hasOwn(operators, key)
}

function clear() {
  entry.value = '0'
  pending.value = null
  replaceEntry.value = true
  error.value = ''
}

function calculate() {
  if (!pending.value || replaceEntry.value) return
  const { value, operator } = pending.value
  const right = Number(entry.value)
  const result = operators[operator].calculate(value, right)
  pending.value = null
  replaceEntry.value = true
  if (Number.isFinite(result)) {
    entry.value = String(Number(result.toPrecision(12)))
  } else {
    error.value = operator === '/' && right === 0 ? '不能除以零' : '结果超出范围'
  }
}

function press(key: string) {
  if (key === 'Escape') {
    clear()
  } else if (/^[0-9.]$/.test(key)) {
    if (error.value) clear()
    if (replaceEntry.value) entry.value = '0'
    replaceEntry.value = false
    if (key === '.') {
      if (!entry.value.includes('.')) entry.value += '.'
    } else if (entry.value.replace(/[-.]/g, '').length < 12) {
      entry.value = entry.value === '0' ? key : entry.value + key
    }
  } else if (!error.value) {
    if (isOperator(key)) {
      calculate()
      if (!error.value) {
        pending.value = { value: Number(entry.value), operator: key }
        replaceEntry.value = true
      }
    } else if (key === '=') {
      calculate()
    } else if (key === '±' && Number(entry.value) !== 0 && (!pending.value || !replaceEntry.value)) {
      entry.value = entry.value.startsWith('-') ? entry.value.slice(1) : `-${entry.value}`
    } else if (key === 'Backspace' && !replaceEntry.value) {
      const remaining = entry.value.slice(0, -1)
      entry.value = remaining && remaining !== '-' ? remaining : '0'
    }
  }
}

function handleKey(event: KeyboardEvent) {
  if (event.isComposing || event.ctrlKey || event.metaKey || event.altKey) return
  // Enter 继续激活已聚焦的按钮，焦点在面板时用于求值。
  const key = event.key === 'Enter' && event.target === event.currentTarget ? '=' : event.key
  if (!keys.includes(key)) return
  event.preventDefault()
  event.stopPropagation()
  press(key)
}
</script>

<template>
  <section
    class="grid h-full min-h-0 grid-cols-[minmax(0,2fr)_minmax(0,3fr)] gap-2 rounded-md outline-none focus-visible:ring-2 focus-visible:ring-ring"
    aria-label="计算器"
    tabindex="0"
    @keydown="handleKey"
  >
    <Card class="min-w-0 justify-center gap-1 rounded-lg bg-muted/50 px-2.5 py-2 shadow-none">
      <span class="truncate text-xs text-muted-foreground" :title="expression ?? undefined">{{ expression ?? '计算器' }}</span>
      <output class="truncate text-lg font-semibold tabular-nums" aria-label="计算结果" :title="error || entry">{{ error || entry }}</output>
    </Card>
    <div class="grid min-h-0 grid-cols-4 grid-rows-5 gap-1">
      <Button
        v-for="key in keys"
        :key="key"
        type="button"
        size="sm"
        :variant="key === '=' ? 'default' : isOperator(key) ? 'outline' : 'secondary'"
        class="h-full min-h-0 min-w-0 px-0 py-0 has-[>svg]:px-0"
        :class="{ 'col-span-2': key === '0', 'border border-border': key !== '=' && !isOperator(key) }"
        :aria-label="isOperator(key) ? operators[key].name : keyNames[key]"
        @click="press(key)"
      >
        <Delete v-if="key === 'Backspace'" aria-hidden="true" />
        <template v-else>{{ isOperator(key) ? operators[key].label : labels[key] ?? key }}</template>
      </Button>
    </div>
  </section>
</template>
