import { createContext, useContext, useEffect, useState, type ReactNode } from 'react'
import { desktopApi } from '@/api/desktop'

interface GlobalContextValue {
  outputPath: string
  isSidebarCollapsed: boolean
  toggleSidebar: () => void
  /** Rejects when the folder cannot be created or the setting cannot be saved. */
  saveOutputPath: (path: string) => Promise<void>
}

const GlobalContext = createContext<GlobalContextValue | null>(null)

export function GlobalProvider({ children }: { children: ReactNode }) {
  const [outputPath, setOutputPath] = useState('')
  const [isSidebarCollapsed, setIsSidebarCollapsed] = useState(false)

  useEffect(() => {
    desktopApi
      .getSettings()
      .then((settings) => {
        setOutputPath(settings.outputPath)
        setIsSidebarCollapsed(settings.sidePanelCollapsed)
      })
      .catch((error) => console.error('Errore nel caricare le impostazioni:', error))
  }, [])

  const toggleSidebar = () => {
    const collapsed = !isSidebarCollapsed
    setIsSidebarCollapsed(collapsed)
    desktopApi
      .setSidePanelState(collapsed)
      .catch((error) => console.error('Errore nel salvare lo stato della barra laterale:', error))
  }

  const saveOutputPath = async (path: string) => {
    const normalized = path.trim()
    await desktopApi.setCustomOutputPath(normalized)
    setOutputPath(normalized)
  }

  return (
    <GlobalContext.Provider value={{ outputPath, isSidebarCollapsed, toggleSidebar, saveOutputPath }}>
      {children}
    </GlobalContext.Provider>
  )
}

export function useGlobalContext() {
  const context = useContext(GlobalContext)
  if (!context) throw new Error('useGlobalContext must be used inside GlobalProvider')
  return context
}
