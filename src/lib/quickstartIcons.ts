import { AppWindow, BookOpen, Code, FileText, Folder, Gamepad2, Globe, Mail, Music, Rocket, Terminal, Video } from 'lucide-vue-next'

export const QUICKSTART_ICONS = {
  app: { label: '应用', component: AppWindow },
  file: { label: '文件', component: FileText },
  folder: { label: '文件夹', component: Folder },
  website: { label: '网站', component: Globe },
  mail: { label: '邮件', component: Mail },
  book: { label: '阅读', component: BookOpen },
  music: { label: '音乐', component: Music },
  video: { label: '视频', component: Video },
  game: { label: '游戏', component: Gamepad2 },
  code: { label: '代码', component: Code },
  terminal: { label: '终端', component: Terminal },
  rocket: { label: '火箭', component: Rocket },
}

export const QUICKSTART_EMOJIS = ['🚀', '🌐', '📁', '📄', '📚', '🎵', '🎬', '🎮', '🛠️', '💻', '✉️', '⭐']
export type QuickstartIcon = { kind: 'library'; value: keyof typeof QUICKSTART_ICONS } | { kind: 'emoji'; value: string }

export function parseQuickstartIcon(raw: unknown): QuickstartIcon | undefined {
  if (!raw || typeof raw !== 'object' || !('kind' in raw) || !('value' in raw) || typeof raw.value !== 'string') return
  if (raw.kind === 'library' && Object.hasOwn(QUICKSTART_ICONS, raw.value)) {
    return { kind: 'library', value: raw.value as keyof typeof QUICKSTART_ICONS }
  }
  if (raw.kind === 'emoji' && QUICKSTART_EMOJIS.includes(raw.value)) return { kind: 'emoji', value: raw.value }
}
