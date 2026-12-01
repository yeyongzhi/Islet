import type { InjectionKey, Ref } from 'vue'

export const panelBoundaryKey: InjectionKey<Ref<HTMLElement | null>> = Symbol('panelBoundary')
