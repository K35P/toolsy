import { useEffect, useRef } from 'react'
import { desktopApi } from '@/api/desktop'

const isMac = desktopApi.platform === 'darwin'

/** Label of the main modifier key, to be followed by the other key. */
export const shortcutKey = isMac ? '⌘' : 'Ctrl+'

/** Runs an action when its key is pressed with Cmd (macOS) or Ctrl. */
export function useShortcuts(actions: Record<string, () => unknown>) {
  // The listener is registered once, but must always call the latest actions.
  const latestActions = useRef(actions)
  latestActions.current = actions

  useEffect(() => {
    const listener = (event: KeyboardEvent) => {
      const action = latestActions.current[event.key]
      if (!action || event.repeat || !(isMac ? event.metaKey : event.ctrlKey)) return
      event.preventDefault()
      void action()
    }
    window.addEventListener('keydown', listener)
    return () => window.removeEventListener('keydown', listener)
  }, [])
}
