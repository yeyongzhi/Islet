import type { InjectionKey } from 'vue'

/** 面板请求收起灵动岛（如取色前让位），由 IslandPanel 注入、IslandView 实现 */
export const panelCollapseKey: InjectionKey<() => void> = Symbol('panel-collapse')
