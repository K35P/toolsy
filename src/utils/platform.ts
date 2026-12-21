import { desktopApi } from '@/api/desktop'

const isMac = desktopApi.platform === 'darwin'

/** Label of the main modifier key, to be followed by the other key. */
export const shortcutKey = isMac ? '⌘' : 'Ctrl+'

export const hasShortcutModifier = (event: KeyboardEvent) => (isMac ? event.metaKey : event.ctrlKey)
