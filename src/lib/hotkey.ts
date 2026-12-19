export interface HotkeyCombo {
  ctrl: boolean
  alt: boolean
  shift: boolean
  meta: boolean
  key: string
}

const MODIFIER_KEYS = new Set(['Control', 'Alt', 'Shift', 'Meta'])

/** 解析 "Ctrl+Alt+I" 形式的组合键文本 */
export function parseHotkey(text: string): HotkeyCombo {
  const combo: HotkeyCombo = { ctrl: false, alt: false, shift: false, meta: false, key: '' }
  for (const part of text.split('+').map(p => p.trim()).filter(Boolean)) {
    const lower = part.toLowerCase()
    if (lower === 'ctrl' || lower === 'control') combo.ctrl = true
    else if (lower === 'alt' || lower === 'option') combo.alt = true
    else if (lower === 'shift') combo.shift = true
    else if (lower === 'meta' || lower === 'win' || lower === 'super' || lower === 'cmd') combo.meta = true
    else combo.key = part.toUpperCase()
  }
  return combo
}

/** 组合键是否可注册：必须含 Ctrl/Alt/Win 修饰键，主键限字母/数字/F1-F24/空格 */
export function isValidHotkey(combo: HotkeyCombo): boolean {
  if (!(combo.ctrl || combo.alt || combo.meta)) return false
  if (!combo.key) return false
  return /^[A-Z]$/.test(combo.key) || /^[0-9]$/.test(combo.key)
    || /^F([1-9]|1[0-9]|2[0-4])$/.test(combo.key) || combo.key === 'SPACE'
}

/** 组合键的展示文本 */
export function formatHotkey(combo: HotkeyCombo): string {
  const parts: string[] = []
  if (combo.ctrl) parts.push('Ctrl')
  if (combo.alt) parts.push('Alt')
  if (combo.shift) parts.push('Shift')
  if (combo.meta) parts.push('Win')
  if (combo.key) parts.push(combo.key === 'SPACE' ? 'Space' : combo.key)
  return parts.join('+')
}

/**
 * 从键盘事件捕获组合键。
 * 返回 null 表示按了 Esc（取消）；undefined 表示不是有效组合（继续等待）。
 */
export function captureHotkey(event: KeyboardEvent): HotkeyCombo | null | undefined {
  event.preventDefault()
  event.stopPropagation()
  if (event.key === 'Escape') return null
  if (MODIFIER_KEYS.has(event.key)) return undefined
  const combo: HotkeyCombo = {
    ctrl: event.ctrlKey,
    alt: event.altKey,
    shift: event.shiftKey,
    meta: event.metaKey,
    key: event.key === ' ' ? 'SPACE' : event.key.toUpperCase(),
  }
  return isValidHotkey(combo) ? combo : undefined
}
