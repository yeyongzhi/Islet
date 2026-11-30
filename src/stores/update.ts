import { defineStore } from 'pinia'
import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

export const useUpdateStore = defineStore('update', () => {
  const busy = ref(false)
  const message = ref('')
  const changelog = ref('')
  const version = ref('')
  const stage = ref('')
  const dialogOpen = ref(false)
  async function init(autoDownload: boolean) {
    await listen<{ stage: string; version?: string; message?: string; downloaded?: number; total?: number; changelog?: string }>('island://update-progress', ({ payload }) => {
      if (payload.stage === 'changelog') { changelog.value = payload.changelog ?? ''; return }
      if (payload.stage === 'done') {
        if (payload.message) message.value = payload.message
        if (payload.message === '当前已是最新版本') stage.value = ''
        return
      }
      stage.value = payload.stage
      if (payload.version) version.value = payload.version
      if (payload.stage === 'check') message.value = '正在检查更新…'
      else if (payload.stage === 'download') message.value = payload.total ? `正在下载 v${payload.version}：${Math.floor((payload.downloaded ?? 0) / payload.total * 100)}%` : `正在下载 v${payload.version}…`
      else if (payload.stage === 'error') message.value = `更新失败：${payload.message ?? '请重试'}`
      else if (payload.stage === 'available' || payload.stage === 'ready') {
        message.value = payload.stage === 'ready' ? `v${payload.version} 已下载，等待安装` : `发现新版本 v${payload.version}`
        dialogOpen.value = true
        void invoke('open_settings').catch(() => {})
      }
    })
    if (import.meta.env.PROD) void check(autoDownload)
  }
  async function check(download = false) {
    if (busy.value) return
    busy.value = true
    try { message.value = await invoke<string>('check_update', { download }) }
    catch (error) { message.value = `更新失败：${String(error)}` }
    finally { busy.value = false }
  }
  async function confirm() {
    dialogOpen.value = false
    if (stage.value === 'ready') {
      try { await invoke('install_downloaded_update') }
      catch (error) { message.value = `启动安装失败：${String(error)}` }
    } else { await check(true) }
  }
  return { busy, message, changelog, version, stage, dialogOpen, init, check, confirm }
})
