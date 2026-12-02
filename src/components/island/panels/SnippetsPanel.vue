<script setup lang="ts">
import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { Copy, Pencil, Plus, Trash2 } from 'lucide-vue-next'
import { toast } from 'vue-sonner'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Textarea } from '@/components/ui/textarea'
import { ScrollArea } from '@/components/ui/scroll-area'

type Snippet = { id: string; title: string; text: string }
const storageKey = 'islet:snippets'
function loadSnippets(): Snippet[] {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(storageKey) ?? '[]')
    if (Array.isArray(saved)) return saved.filter(item => item && typeof item.id === 'string'
      && typeof item.title === 'string' && typeof item.text === 'string')
  } catch { /* 使用空列表 */ }
  return []
}
const items = ref(loadSnippets())
const draft = ref<Snippet | null>(null)

function addSnippet() {
  draft.value = { id: crypto.randomUUID(), title: '', text: '' }
}

function saveItems(next: Snippet[]) {
  try {
    localStorage.setItem(storageKey, JSON.stringify(next))
    items.value = next
    return true
  } catch {
    toast.error('快捷文本保存失败')
    return false
  }
}

function saveDraft() {
  if (!draft.value?.title.trim() || !draft.value.text.trim()) return
  const item = { ...draft.value, title: draft.value.title.trim() }
  const next = items.value.some(entry => entry.id === item.id)
    ? items.value.map(entry => entry.id === item.id ? item : entry)
    : [item, ...items.value]
  if (saveItems(next)) draft.value = null
}

async function copy(item: Snippet) {
  try {
    await invoke('write_clipboard', { text: item.text })
    toast('已复制')
  } catch { toast.error('复制失败') }
}
</script>

<template>
  <div class="flex min-h-0 flex-col gap-1.5">
    <form v-if="draft" class="grid min-h-0 flex-1 grid-rows-[auto_minmax(0,1fr)_auto] gap-1" @submit.prevent="saveDraft">
      <Input v-model="draft.title" class="h-7" maxlength="40" placeholder="名称" aria-label="快捷文本名称" />
      <Textarea v-model="draft.text" class="h-full min-h-0 resize-none px-2 py-1" maxlength="4096" placeholder="要复制的文字" aria-label="快捷文本内容" />
      <div class="flex justify-end gap-1">
        <Button type="button" size="xs" variant="ghost" @click="draft = null">取消</Button>
        <Button type="submit" size="xs" :disabled="!draft.title.trim() || !draft.text.trim()">保存</Button>
      </div>
    </form>
    <template v-else>
      <div class="flex items-center justify-between">
        <span class="text-xs text-muted-foreground">{{ items.length ? `${items.length} 条文本` : '保存常用回复、命令或链接' }}</span>
        <Button size="xs" variant="secondary" @click="addSnippet"><Plus class="size-4" />添加</Button>
      </div>
      <ScrollArea v-if="items.length" class="min-h-0 flex-1">
        <ul class="flex flex-col gap-1 pr-2">
          <li v-for="item in items" :key="item.id" class="flex min-w-0 items-center gap-1 rounded-lg bg-muted/50 px-1">
            <Button variant="ghost" size="sm" class="min-w-0 flex-1 justify-start px-1.5" :aria-label="`复制 ${item.title}`" :title="item.text" @click="copy(item)">
              <Copy /><span class="truncate">{{ item.title }}</span>
            </Button>
            <Button variant="ghost" size="icon-xs" :aria-label="`编辑 ${item.title}`" @click="draft = { ...item }"><Pencil class="size-4" /></Button>
            <Button variant="ghost" size="icon-xs" :aria-label="`删除 ${item.title}`" @click="saveItems(items.filter(entry => entry.id !== item.id))"><Trash2 class="size-4" /></Button>
          </li>
        </ul>
      </ScrollArea>
    </template>
  </div>
</template>
