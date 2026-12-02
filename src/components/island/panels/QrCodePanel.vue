<script setup lang="ts">
import { computed, ref } from 'vue'
import QRCode from 'qrcode'
import { QrCode } from 'lucide-vue-next'
import { Card } from '@/components/ui/card'
import { InputGroup, InputGroupAddon, InputGroupButton, InputGroupTextarea } from '@/components/ui/input-group'

const text = ref('')
const generatedText = ref('')
const image = ref('')
const error = ref('')
const size = computed(() => new TextEncoder().encode(text.value).length)
const isCurrent = computed(() => image.value && generatedText.value === text.value)
const maxBytes = 180

async function generate() {
  const value = text.value
  if (!value.trim() || size.value > maxBytes) return
  error.value = ''
  try {
    image.value = await QRCode.toDataURL(value, { errorCorrectionLevel: 'M', scale: 8, margin: 4 })
    generatedText.value = value
  } catch { error.value = '生成失败，请缩短内容后重试' }
}
</script>

<template>
  <div class="flex min-h-0 items-stretch gap-2 p-1">
    <form class="flex min-h-0 min-w-0 flex-1 flex-col" @submit.prevent="generate">
      <InputGroup class="min-h-0 flex-1">
        <InputGroupTextarea v-model="text" class="min-h-0 px-2 py-1.5" aria-label="二维码内容" placeholder="输入链接或文字" maxlength="180" :aria-invalid="size > maxBytes" />
        <InputGroupAddon align="block-end" class="shrink-0 justify-between gap-1 px-2 py-1">
          <p v-if="error || size > maxBytes" role="status" class="text-xs text-destructive">{{ size > maxBytes ? '内容过长' : error }}</p>
          <span v-else class="text-xs text-muted-foreground">{{ size }} / {{ maxBytes }} 字节</span>
          <InputGroupButton type="submit" size="xs" variant="default" class="shrink-0" :disabled="!text.trim() || size > maxBytes || !!isCurrent">生成</InputGroupButton>
        </InputGroupAddon>
      </InputGroup>
    </form>
    <Card class="aspect-square h-[min(100%,9rem)] max-w-[48%] shrink-0 items-center justify-center self-center overflow-hidden rounded-lg bg-muted/50 p-0 shadow-none">
      <img v-if="isCurrent" :src="image" alt="生成的二维码" class="h-full w-full object-contain [image-rendering:pixelated]" />
      <QrCode v-else class="size-4 text-muted-foreground" aria-hidden="true" />
    </Card>
  </div>
</template>
