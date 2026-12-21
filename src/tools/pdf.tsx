import { createContext, useContext, useRef, useState, type ReactNode } from 'react'
import { desktopApi } from '@/api/desktop'
import { messages } from '@/i18n'
import type { PdfOutput } from '@/types/desktop-api'
import { errorMessage, fileName, fileStem, isPdf, isSupportedImage } from '@/utils/fileManager'

export interface PdfPage {
  id: number
  path: string
  /** Zero-based page number, null for pictures. */
  page: number | null
  /** Clockwise, in degrees. */
  rotation: number
}

export interface PdfOptions {
  kind: 'single' | 'pages' | 'images'
  format: 'jpeg' | 'png'
  dpi: 150 | 300
  name: string
}

interface PdfContextValue {
  pages: PdfPage[]
  options: PdfOptions
  setOptions: (options: PdfOptions) => void
  isLoading: boolean
  /** From 0 to 1 while saving, otherwise null. */
  progress: number | null
  /** Last output, until something changes. */
  output: PdfOutput | null
  notice: string
  setNotice: (notice: string) => void
  addFiles: (paths: string[]) => Promise<void>
  movePage: (id: number, position: number) => void
  rotatePages: (ids: number[]) => void
  removePage: (id: number) => void
  clear: () => void
  save: () => Promise<void>
}

const DEFAULT_OPTIONS: PdfOptions = { kind: 'single', format: 'jpeg', dpi: 150, name: '' }

const PdfContext = createContext<PdfContextValue | null>(null)

export function PdfProvider({ children }: { children: ReactNode }) {
  const [pages, setPagesState] = useState<PdfPage[]>([])
  const [options, setOptionsState] = useState(DEFAULT_OPTIONS)
  const [loadingCount, setLoadingCount] = useState(0)
  const [progress, setProgress] = useState<number | null>(null)
  const [output, setOutput] = useState<PdfOutput | null>(null)
  const [notice, setNotice] = useState('')
  const nextId = useRef(1)

  const setPages: typeof setPagesState = (value) => {
    setPagesState(value)
    setOutput(null)
  }

  const setOptions = (newOptions: PdfOptions) => {
    setOptionsState(newOptions)
    setOutput(null)
  }

  const addFiles = async (paths: string[]) => {
    const problems: string[] = []
    setNotice('')
    setLoadingCount((count) => count + 1)
    for (const path of paths) {
      try {
        if (!isPdf(path) && !isSupportedImage(path)) throw 'formatUnsupported'
        const count = isPdf(path) ? await desktopApi.getPdfPageCount(path) : null
        const added = Array.from({ length: count ?? 1 }, (_, index): PdfPage => ({
          id: nextId.current++,
          path,
          page: count === null ? null : index,
          rotation: 0,
        }))
        setPages((current) => [...current, ...added])
        setOptionsState((current) => ({ ...current, name: current.name || fileStem(path) }))
      } catch (error) {
        problems.push(`${fileName(path)}: ${errorMessage(error, messages().errors.fileUnreadable)}`)
      }
    }
    setLoadingCount((count) => count - 1)
    setNotice(problems.join('\n'))
  }

  const movePage = (id: number, position: number) =>
    setPages((current) => {
      const page = current.find((item) => item.id === id)
      if (!page || position < 0 || position >= current.length || current[position] === page) return current
      const others = current.filter((item) => item !== page)
      return [...others.slice(0, position), page, ...others.slice(position)]
    })

  const rotatePages = (ids: number[]) =>
    setPages((current) =>
      current.map((page) => (ids.includes(page.id) ? { ...page, rotation: (page.rotation + 90) % 360 } : page)),
    )

  const removePage = (id: number) => setPages((current) => current.filter((page) => page.id !== id))

  const clear = () => {
    setPages([])
    setOptionsState((current) => ({ ...current, name: '' }))
    setNotice('')
  }

  const save = async () => {
    if (progress !== null || pages.length === 0) return
    setNotice('')
    setOutput(null)
    setProgress(0)
    try {
      setOutput(await desktopApi.savePdf(pages, options, (done) => setProgress(done / pages.length)))
    } catch (error) {
      setNotice(errorMessage(error, messages().errors.pdfNotCreated))
    }
    setProgress(null)
  }

  return (
    <PdfContext.Provider
      value={{
        pages,
        options,
        setOptions,
        isLoading: loadingCount > 0,
        progress,
        output,
        notice,
        setNotice,
        addFiles,
        movePage,
        rotatePages,
        removePage,
        clear,
        save,
      }}
    >
      {children}
    </PdfContext.Provider>
  )
}

export function usePdf() {
  const context = useContext(PdfContext)
  if (!context) throw new Error('usePdf must be used inside PdfProvider')
  return context
}
