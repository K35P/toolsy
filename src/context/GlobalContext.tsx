import { createContext, useContext, useEffect, useLayoutEffect, useState, type ReactNode } from 'react'
import { desktopApi } from '@/api/desktop'
import { applyLanguage } from '@/i18n'
import { applyTheme } from '@/theme'

interface GlobalContextValue {
  /** "system" or a language. */
  language: string
  /** "system", "light" or "dark". */
  theme: string
  /** Shows the change at once. Rejects when it cannot be saved. */
  saveLanguage: (language: string) => Promise<void>
  saveTheme: (theme: string) => Promise<void>
  checksUpdates: boolean
  saveChecksUpdates: (checksUpdates: boolean) => Promise<void>
  outputPath: string
  isSidebarCollapsed: boolean
  toggleSidebar: () => void
  /** Rejects when the folder cannot be created or the setting cannot be saved. */
  saveOutputPath: (path: string) => Promise<void>
}

const GlobalContext = createContext<GlobalContextValue | null>(null)

export function GlobalProvider({ children }: { children: ReactNode }) {
  const [isReady, setIsReady] = useState(false)
  const [language, setLanguage] = useState('system')
  const [theme, setTheme] = useState('system')
  const [checksUpdates, setChecksUpdates] = useState(false)
  const [outputPath, setOutputPath] = useState('')
  const [isSidebarCollapsed, setIsSidebarCollapsed] = useState(false)

  useEffect(() => {
    desktopApi
      .getSettings()
      .then((settings) => {
        setLanguage(settings.language)
        setTheme(settings.theme)
        setChecksUpdates(settings.checkUpdates)
        setOutputPath(settings.outputPath)
        setIsSidebarCollapsed(settings.sidePanelCollapsed)
      })
      .catch((error) => console.error('Settings not loaded:', error))
      .finally(() => setIsReady(true))
  }, [])

  // Before drawing, so that the first frame is already right.
  useLayoutEffect(() => applyLanguage(language), [language])
  useLayoutEffect(() => {
    if (isReady) applyTheme(theme)
  }, [isReady, theme])

  const saveLanguage = async (value: string) => {
    setLanguage(value)
    await desktopApi.updateSettings({ language: value })
  }

  const saveTheme = async (value: string) => {
    setTheme(value)
    await desktopApi.updateSettings({ theme: value })
  }

  const saveChecksUpdates = async (value: boolean) => {
    setChecksUpdates(value)
    await desktopApi.updateSettings({ checkUpdates: value })
  }

  const toggleSidebar = () => {
    const collapsed = !isSidebarCollapsed
    setIsSidebarCollapsed(collapsed)
    desktopApi
      .setSidePanelState(collapsed)
      .catch((error) => console.error('Sidebar state not saved:', error))
  }

  const saveOutputPath = async (path: string) => {
    const normalized = path.trim()
    await desktopApi.setCustomOutputPath(normalized)
    setOutputPath(normalized)
  }

  if (!isReady) return null

  return (
    <GlobalContext.Provider
      value={{
        language,
        theme,
        saveLanguage,
        saveTheme,
        checksUpdates,
        saveChecksUpdates,
        outputPath,
        isSidebarCollapsed,
        toggleSidebar,
        saveOutputPath,
      }}
    >
      {children}
    </GlobalContext.Provider>
  )
}

export function useGlobalContext() {
  const context = useContext(GlobalContext)
  if (!context) throw new Error('useGlobalContext must be used inside GlobalProvider')
  return context
}
