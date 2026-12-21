import { createContext, useContext, useEffect, useRef, useState, type ReactNode } from 'react'
import { desktopApi } from '@/api/desktop'
import { messages } from '@/i18n'
import { errorMessage } from '@/utils/fileManager'
import { useGlobalContext } from './GlobalContext'

const DAY = 24 * 60 * 60 * 1000

interface UpdateContextValue {
  status: 'idle' | 'checking' | 'current' | 'available' | 'downloading' | 'ready' | 'installing'
  /** New version, when there is one. */
  version: string
  /** Of the download, from 0 to 1. */
  progress: number
  error: string
  check: () => Promise<void>
  download: () => Promise<void>
  install: () => Promise<void>
}

const UpdateContext = createContext<UpdateContextValue | null>(null)

export function UpdateProvider({ children }: { children: ReactNode }) {
  const { checksUpdates } = useGlobalContext()
  const [status, setStatusState] = useState<UpdateContextValue['status']>('idle')
  const [version, setVersion] = useState('')
  const [progress, setProgress] = useState(0)
  const [error, setError] = useState('')
  // Always the latest one, also for the timer.
  const latestStatus = useRef(status)

  const setStatus = (value: typeof status) => {
    latestStatus.current = value
    setStatusState(value)
  }

  /** Goes to `fallback` when the action fails. */
  const run = async (during: typeof status, fallback: typeof status, action: () => Promise<void>) => {
    setError('')
    setStatus(during)
    try {
      await action()
    } catch (actionError) {
      setStatus(fallback)
      setError(errorMessage(actionError, messages().failures.generic))
    }
  }

  const found = (next: typeof status) => (newVersion: string | null) => {
    setVersion(newVersion ?? '')
    setStatus(newVersion ? next : 'current')
  }

  const check = () =>
    run('checking', 'idle', async () => found('available')(await desktopApi.checkUpdate()))

  const download = () =>
    run('downloading', 'available', async () => {
      setProgress(0)
      found('ready')(await desktopApi.downloadUpdate(setProgress))
    })

  const install = () => run('installing', 'ready', () => desktopApi.installUpdate())

  useEffect(() => {
    if (!checksUpdates || !desktopApi.isAvailable) return
    const checkQuietly = async () => {
      if (latestStatus.current !== 'idle' && latestStatus.current !== 'current') return
      // Being offline is normal for this app: only a check asked by the user shows errors.
      const newVersion = await desktopApi.checkUpdate().catch(() => null)
      if (newVersion && ['idle', 'current'].includes(latestStatus.current)) found('available')(newVersion)
    }
    void checkQuietly()
    const timer = setInterval(checkQuietly, DAY)
    return () => clearInterval(timer)
  }, [checksUpdates])

  return (
    <UpdateContext.Provider value={{ status, version, progress, error, check, download, install }}>
      {children}
    </UpdateContext.Provider>
  )
}

export function useUpdate() {
  const context = useContext(UpdateContext)
  if (!context) throw new Error('useUpdate must be used inside UpdateProvider')
  return context
}
