<script lang="ts" setup>
import { Pause, Play, SkipBack, SkipForward } from 'lucide-vue-next'
import { computed, onActivated, onDeactivated, onBeforeUnmount, ref, watch } from 'vue'
import illustration from '@/assets/panel-illustrations/music.png'
import { Button } from '@/components/ui/button'
import { Slider } from '@/components/ui/slider'
import { useMusicStore, type MediaAction } from '@/stores/music'

const music = useMusicStore()

let releaseMusic: (() => void) | undefined
onActivated(() => { releaseMusic ??= music.acquirePolling() })
function stopMusicPolling() { releaseMusic?.(); releaseMusic = undefined }
onDeactivated(stopMusicPolling)
onBeforeUnmount(stopMusicPolling)

const hasTrack = computed(() => !!music.state?.title)
const playerName = computed(() => {
  const player = music.state?.player?.replace(/ · 窗口标题$/, '') || ''
  return /(?:^|[\\/])cloudmusic\.exe$/i.test(player) ? '网易云音乐' : player || '未知播放器'
})
const seekValue = ref<number | null>(null)
const displayPosition = computed(() => seekValue.value ?? music.state?.position_secs ?? 0)
watch(() => [music.state?.title, music.state?.artist, music.state?.player], () => { seekValue.value = null })
async function commitSeek(values: number[]) {
  const value = values[0]
  if (value !== undefined) await music.seek(value)
  seekValue.value = null
}
function updateSeek(values: number[] | undefined) {
  const value = values?.[0]
  if (value === undefined) return
  seekValue.value = value
}

function fmt(total: number) {
  const safe = Math.max(0, Math.floor(total))
  const m = Math.floor(safe / 60).toString().padStart(2, '0')
  const s = (safe % 60).toString().padStart(2, '0')
  return `${m}:${s}`
}

function toggle() {
  const action: MediaAction = music.state?.playing ? 'pause' : 'play'
  music.control(action)
}
</script>

<template>
  <!-- 音乐面板：左封面 / 右曲名进度与控制（SMTC 读取本机播放器） -->
  <div class="relative flex h-full flex-col items-center justify-center gap-3 overflow-hidden">
    <!-- 空状态：读取中 / 无媒体会话 / 读取失败 -->
    <template v-if="!hasTrack">
      <img :src="illustration" class="size-16 object-contain" alt="" aria-hidden="true" />
      <div class="text-center">
        <p class="text-sm font-medium">{{ music.error ? '播放器状态不可用' : !music.loaded ? '正在读取播放器状态…' : '未在播放' }}</p>
        <p class="mt-1 text-xs text-muted-foreground">
          {{ music.error ? '无法读取播放器状态，请稍后重试' : music.loaded ? '请在播放器开始播放，并启用系统媒体控制' : '正在通过系统媒体控制读取' }}
        </p>
      </div>
      <Button v-if="music.error" variant="secondary" size="sm" @click="music.refresh()">重试</Button>
    </template>

    <!-- 封面、歌词与控制 -->
    <template v-else>
      <div class="flex h-full min-h-0 w-full flex-col gap-2">
        <div class="flex min-h-0 min-w-0 flex-1 items-stretch gap-2 pl-6">
          <div class="relative aspect-square h-full max-w-[38%] shrink-0 overflow-hidden rounded-lg bg-muted">
            <img v-if="music.thumbnail" :src="music.thumbnail" class="absolute inset-0 size-full object-cover" alt="专辑封面" @error="music.thumbnail = null" />
            <div v-else class="absolute inset-0 flex items-center justify-center"><img :src="illustration" class="size-10 object-contain" alt="" aria-hidden="true" /></div>
          </div>
          <div class="flex min-h-0 min-w-0 flex-1 flex-col gap-1">
            <div class="min-w-0 shrink-0 text-center">
              <p class="truncate text-sm font-semibold leading-tight" :title="`${music.state!.title} - ${music.state!.artist || playerName}`">{{ music.state!.title }} <span class="text-xs font-normal text-muted-foreground">— {{ music.state!.artist || playerName }}</span></p>
              <p v-if="music.controlError || music.error" class="truncate text-xs text-muted-foreground">{{ music.controlError || '状态读取失败' }}</p>
            </div>
            <div class="flex min-h-0 flex-1 items-center justify-center overflow-hidden" aria-label="歌词">
              <div v-if="music.lyrics.length" class="relative w-full min-w-0 text-center text-xs leading-4 [overflow-wrap:anywhere]">
                <p class="absolute bottom-full w-full text-muted-foreground">{{ music.lyrics[music.currentLyricIndex - 1]?.text }}</p>
                <p class="font-semibold text-primary">{{ music.currentLyric || '♪' }}</p>
                <p class="absolute top-full w-full text-muted-foreground">{{ music.lyrics[music.currentLyricIndex + 1]?.text }}</p>
              </div>
              <p v-else class="text-center text-xs text-muted-foreground">{{ music.lyricStatus === 'loading' ? '歌词加载中…' : music.lyrics.length ? '♪' : '暂无逐句歌词' }}</p>
            </div>
          </div>
        </div>
        <div v-if="music.state!.duration_secs > 0" class="flex shrink-0 items-center gap-2 text-xs text-muted-foreground tabular-nums">
          <span>{{ fmt(displayPosition) }}</span>
          <Slider :model-value="[Math.min(displayPosition, music.state!.duration_secs)]" :max="music.state!.duration_secs" :step="1" :disabled="!music.state!.can_seek" aria-label="播放进度" @update:model-value="updateSeek" @value-commit="commitSeek" />
          <span>{{ fmt(music.state!.duration_secs) }}</span>
        </div>
        <p v-if="music.state!.duration_secs > 0 && !music.state!.can_seek" class="shrink-0 text-center text-xs text-muted-foreground">当前播放器不支持后台调整进度</p>
        <p v-if="music.state!.duration_secs <= 0" class="shrink-0 text-center text-xs text-muted-foreground">播放器未提供播放进度</p>
        <div class="flex shrink-0 items-center justify-center gap-2">
          <Button variant="ghost" size="icon" class="size-7 flex-1" aria-label="上一曲" :disabled="!music.state!.can_prev" @click="music.control('prev')"><SkipBack /></Button>
          <Button size="icon" class="size-7 flex-1" :aria-label="music.state!.playing ? '暂停' : '播放'" :disabled="music.state!.playing ? !music.state!.can_pause : !music.state!.can_play" @click="toggle"><Transition name="play-state" mode="out-in"><Pause v-if="music.state!.playing" key="pause" /><Play v-else key="play" /></Transition></Button>
          <Button variant="ghost" size="icon" class="size-7 flex-1" aria-label="下一曲" :disabled="!music.state!.can_next" @click="music.control('next')"><SkipForward /></Button>
        </div>
      </div>
    </template>
  </div>
</template>

<style scoped>
.play-state-enter-active, .play-state-leave-active { transition: opacity 100ms ease, transform 100ms ease; }
.play-state-enter-from, .play-state-leave-to { opacity: 0; transform: scale(0.75); }
@media (prefers-reduced-motion: reduce) {
  .play-state-enter-active, .play-state-leave-active { transition: none; }
}
</style>
