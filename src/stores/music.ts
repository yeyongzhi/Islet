import { invoke } from '@tauri-apps/api/core'
import { defineStore } from 'pinia'
import { computed, ref, shallowRef } from 'vue'

export interface MediaState {
  title: string
  artist: string
  position_secs: number
  duration_secs: number
  playing: boolean
  player: string
  can_play: boolean
  can_pause: boolean
  can_next: boolean
  can_prev: boolean
  can_seek: boolean
  title_only: boolean
  netease_track_id: string | null
}

export type MediaAction = 'play' | 'pause' | 'next' | 'prev'

interface LyricLine { time: number; text: string }
function parseLyrics(lrc: string): LyricLine[] {
  const lines: LyricLine[] = []
  for (const line of lrc.split(/\r?\n/)) {
    const stamps = [...line.matchAll(/\[(\d{1,3}):(\d{1,2}(?:\.\d{1,3})?)\]/g)]
    const text = line.replace(/\[[^\]]*\]/g, '').trim()
    if (!text) continue
    for (const stamp of stamps) lines.push({ time: Number(stamp[1]) * 60 + Number(stamp[2]), text })
  }
  return lines.sort((a, b) => a.time - b.time)
}

export const useMusicStore = defineStore('music', () => {
  const state = ref<MediaState | null>(null)
  /** 专辑封面 data URL（仅在曲名变化时重新拉取） */
  const thumbnail = ref<string | null>(null)
  const error = ref('')
  const controlError = ref('')
  /** 首次状态读取是否已完成（区分「正在读取」与「未在播放」） */
  const loaded = ref(false)
  const lyrics = shallowRef<LyricLine[]>([])
  const lyricStatus = ref<'idle' | 'loading' | 'ready' | 'unavailable'>('idle')
  const currentLyricIndex = computed(() => {
    const position = state.value?.position_secs ?? 0
    let index = -1
    for (let i = 0; i < lyrics.value.length && lyrics.value[i]!.time <= position; i++) index = i
    return index
  })
  const currentLyric = computed(() => lyrics.value[currentLyricIndex.value]?.text ?? '')
  let lyricKey = ''
  const lyricCache = new Map<string, LyricLine[]>()
  let lyricGeneration = 0
  let timer: number | undefined
  let fullUsers = 0
  let faceUsers = 0
  let lastTitle = ''
  let thumbnailRequest = ''
  let thumbnailAttemptAt = 0
  let lastTrack = ''
  let lastReportedPosition: number | null = null
  let positionBase = 0
  let positionAt = 0
  let lastPoll = 0
  /** 连续空媒体会话次数：超过阈值后退避刷新，避免无播放器时高频轮询 */
  let emptyStreak = 0
  let polling = false
  let seeking = false
  let seekGeneration = 0
  let pendingSeek: number | null = null
  let seekTask: Promise<void> | null = null

  function currentPosition(now: number) {
    const elapsed = state.value?.playing ? Math.max(0, now - positionAt) / 1000 : 0
    const position = positionBase + elapsed
    return state.value?.duration_secs ? Math.min(position, state.value.duration_secs) : position
  }

  async function refresh() {
    if (polling || seeking) return
    polling = true
    const generation = seekGeneration
    try {
      const next = await invoke<MediaState | null>('get_media_state')
      if (generation !== seekGeneration) return
      const now = performance.now()
      if (next) {
        const key = JSON.stringify([next.player, next.title, next.artist])
        const changed = key !== lastTrack
        const reported = Math.max(0, next.position_secs)
        const estimated = state.value ? currentPosition(now) : reported
        // 播放状态切换时播放器的时间轴可能滞后，沿用当前进度，避免歌词倒跳。
        const playbackChanged = !changed && state.value && next.playing !== state.value.playing
        positionBase = playbackChanged && Math.abs(reported - estimated) < 2
          ? estimated
          : changed || lastReportedPosition === null || reported !== lastReportedPosition ? reported : estimated
        positionAt = now
        lastTrack = key
        lastReportedPosition = reported
        next.position_secs = next.duration_secs > 0 ? Math.min(positionBase, next.duration_secs) : positionBase
      } else {
        emptyStreak++
        lastTrack = ''
        lastReportedPosition = null
        positionBase = 0
      }
      if (next) emptyStreak = 0
      state.value = next
      error.value = ''
      loaded.value = true
      const sameLyricTrack = next && lyricKey && lastTitle === JSON.stringify([next.player, next.title, next.artist, next.title_only])
      const nextLyricKey = next?.netease_track_id ? `${next.player}:${next.netease_track_id}` : sameLyricTrack ? lyricKey : ''
      if (nextLyricKey !== lyricKey) {
        lyricKey = nextLyricKey
        const generation = ++lyricGeneration
        const cached = lyricCache.get(nextLyricKey)
        lyrics.value = cached ?? []
        lyricStatus.value = cached ? (cached.length ? 'ready' : 'unavailable') : nextLyricKey ? 'loading' : 'idle'
        if (next?.netease_track_id && !cached) {
          invoke<string | null>('get_netease_lyrics', { trackId: next.netease_track_id })
            .then((lrc) => {
              const parsed = lrc ? parseLyrics(lrc) : []
              lyricCache.set(nextLyricKey, parsed)
              if (lyricCache.size > 50) lyricCache.delete(lyricCache.keys().next().value!)
              if (generation !== lyricGeneration) return
              lyrics.value = parsed
              lyricStatus.value = lyrics.value.length ? 'ready' : 'unavailable'
            })
            .catch(() => { if (generation === lyricGeneration) lyricStatus.value = 'unavailable' })
        }
      }
      const title = next ? JSON.stringify([next.player, next.title, next.artist, next.title_only]) : ''
      if (title !== lastTitle) {
        lastTitle = title
        thumbnail.value = null
        thumbnailAttemptAt = 0
      }
      if (next && !next.title_only && !thumbnail.value && thumbnailRequest !== title && (thumbnailAttemptAt === 0 || now - thumbnailAttemptAt >= 5000)) {
        thumbnailAttemptAt = now
        thumbnailRequest = title
        invoke<string | null>('get_media_thumbnail')
          .then((url) => { if (lastTitle === title) thumbnail.value = url })
          .catch(() => { if (lastTitle === title) thumbnail.value = null })
          .finally(() => { if (thumbnailRequest === title) thumbnailRequest = '' })
      }
    } catch (e) {
      error.value = e instanceof Error ? e.message : String(e)
      loaded.value = true
    } finally { polling = false }
  }

  function updatePolling() {
    window.clearInterval(timer)
    timer = undefined
    if (!fullUsers && !faceUsers) return
    void refresh()
    timer = window.setInterval(() => {
      const now = performance.now()
      if (fullUsers && state.value?.playing) state.value.position_secs = currentPosition(now)
      if (now - lastPoll >= (emptyStreak >= 3 ? 15000 : fullUsers ? 1000 : 5000)) { lastPoll = now; void refresh() }
    }, fullUsers ? 250 : 5000)
  }
  function acquirePolling(faceOnly = false) {
    if (faceOnly) faceUsers++
    else fullUsers++
    updatePolling()
    let released = false
    return () => {
      if (released) return
      released = true
      if (faceOnly) faceUsers--
      else fullUsers--
      updatePolling()
    }
  }

  function control(action: MediaAction) {
    controlError.value = ''
    invoke('media_control', { action }).catch(() => {
      controlError.value = '操作失败，播放器可能不支持此控制'
    })
  }

  function seek(position: number): Promise<void> {
    if (!state.value?.can_seek) return Promise.resolve()
    pendingSeek = position
    if (seekTask) return seekTask
    seeking = true
    seekGeneration++
    controlError.value = ''
    const track = lastTrack
    seekTask = (async () => {
      try {
        while (pendingSeek !== null && lastTrack === track) {
          const target = pendingSeek
          pendingSeek = null
          await invoke('media_seek', { positionSecs: target })
          positionBase = Math.max(0, Math.min(target, state.value?.duration_secs ?? target))
          positionAt = performance.now()
          if (state.value) state.value.position_secs = positionBase
        }
      } catch {
        pendingSeek = null
        controlError.value = '调整进度失败，播放器可能不支持此操作'
      } finally {
        pendingSeek = null
        seeking = false
        seekTask = null
      }
    })()
    return seekTask
  }

  return { state, thumbnail, error, controlError, loaded, lyrics, currentLyric, currentLyricIndex, lyricStatus, acquirePolling, refresh, control, seek }
})
