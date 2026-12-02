<script setup lang="ts">
import { invoke } from '@tauri-apps/api/core'
import { Bluetooth, LockKeyhole, Monitor, Volume2, Wifi, Zap } from 'lucide-vue-next'
import { toast } from 'vue-sonner'
import { Button } from '@/components/ui/button'

const controls = [
  { label: '显示', icon: Monitor, target: 'ms-settings:display' },
  { label: '声音', icon: Volume2, target: 'ms-settings:sound' },
  { label: '网络', icon: Wifi, target: 'ms-settings:network-status' },
  { label: '蓝牙', icon: Bluetooth, target: 'ms-settings:bluetooth' },
  { label: '电源', icon: Zap, target: 'ms-settings:powersleep' },
  { label: '锁屏', icon: LockKeyhole },
]

async function activate(control: (typeof controls)[number]) {
  try {
    if (control.target) await invoke('launch_path', { path: control.target })
    else await invoke('lock_workstation')
  } catch {
    toast.error(control.target ? `无法打开${control.label}设置` : '锁屏失败')
  }
}
</script>

<template>
  <div class="grid min-h-0 grid-cols-3 grid-rows-2 items-center gap-1.5 px-1 py-1">
    <Button v-for="control in controls" :key="control.label" size="sm"
      :variant="control.target ? 'secondary' : 'outline'"
      class="h-full max-h-14 min-h-0 min-w-0 flex-col gap-0.5 border border-border px-1 py-0 has-[>svg]:px-1"
      :aria-label="control.target ? `打开 Windows ${control.label}设置` : '锁定 Windows'"
      @click="activate(control)"
    >
      <component :is="control.icon" />
      <span class="text-xs">{{ control.label }}</span>
    </Button>
  </div>
</template>
