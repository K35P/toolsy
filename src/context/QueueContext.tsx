import { createContext, useContext, useRef, useState, type ReactNode } from 'react'
import { desktopApi } from '@/api/desktop'
import type { ConversionResult } from '@/types/desktop-api'
import { errorMessage, isSupportedImage } from '@/utils/fileManager'

export const OUTPUT_FORMATS = ['jpeg', 'png', 'webp', 'avif', 'tiff'] as const
export type OutputFormat = (typeof OUTPUT_FORMATS)[number]

export interface ConversionOptions {
  format: OutputFormat
  quality: number
}

export interface QueueItem {
  id: number
  path: string
  status: 'ready' | 'waiting' | 'converting' | 'done' | 'error'
  /** Options of the last conversion, to tell whether it is worth repeating. */
  options?: ConversionOptions
  result?: ConversionResult
  error?: string
}

interface QueueContextValue {
  items: QueueItem[]
  options: ConversionOptions
  setOptions: (options: ConversionOptions) => void
  /** Files the convert button would process with the current options. */
  convertible: QueueItem[]
  /** Position in the running batch, or null when idle. */
  progress: { current: number; total: number } | null
  notice: string
  setNotice: (notice: string) => void
  addFiles: (paths: string[]) => void
  removeItem: (id: number) => void
  clear: () => void
  convert: () => Promise<void>
}

const OPTIONS_KEY = 'toolsy-conversion-options'

function loadOptions(): ConversionOptions {
  try {
    const saved = JSON.parse(localStorage.getItem(OPTIONS_KEY) ?? '')
    if (OUTPUT_FORMATS.includes(saved.format) && saved.quality >= 1 && saved.quality <= 100) {
      return { format: saved.format, quality: saved.quality }
    }
  } catch {
    // Nothing saved yet, or not readable.
  }
  return { format: 'webp', quality: 80 }
}

const isSameOutput = (a: ConversionOptions, b: ConversionOptions) =>
  a.format === b.format && (a.format === 'png' || a.quality === b.quality)

const QueueContext = createContext<QueueContextValue | null>(null)

export function QueueProvider({ children }: { children: ReactNode }) {
  const [items, setItems] = useState<QueueItem[]>([])
  const [options, setOptionsState] = useState(loadOptions)
  const [progress, setProgress] = useState<QueueContextValue['progress']>(null)
  const [notice, setNotice] = useState('')
  const nextId = useRef(1)
  const removedIds = useRef(new Set<number>())

  const convertible = items.filter(
    (item) =>
      item.status === 'ready' ||
      item.status === 'error' ||
      (item.status === 'done' && item.options && !isSameOutput(item.options, options)),
  )

  const setOptions = (newOptions: ConversionOptions) => {
    setOptionsState(newOptions)
    localStorage.setItem(OPTIONS_KEY, JSON.stringify(newOptions))
  }

  const patch = (id: number, changes: Partial<QueueItem>) =>
    setItems((current) => current.map((item) => (item.id === id ? { ...item, ...changes } : item)))

  const addFiles = (paths: string[]) => {
    const supported = [...new Set(paths.filter(isSupportedImage))]
    const added = supported.map((path): QueueItem => ({ id: nextId.current++, path, status: 'ready' }))
    setItems((current) => {
      const queued = new Set(current.map((item) => item.path))
      return [...current, ...added.filter((item) => !queued.has(item.path))]
    })
    const rejected = paths.filter((path) => !isSupportedImage(path)).length
    setNotice(
      rejected === 0
        ? ''
        : rejected === 1
          ? 'Un file ignorato: formato non supportato.'
          : `${rejected} file ignorati: formato non supportato.`,
    )
  }

  const removeItem = (id: number) => {
    removedIds.current.add(id)
    setItems((current) => current.filter((item) => item.id !== id))
  }

  const clear = () => {
    setItems([])
    setNotice('')
  }

  const convert = async () => {
    if (progress || convertible.length === 0) return
    const batch = convertible
    const ids = new Set(batch.map((item) => item.id))
    setNotice('')
    setItems((current) =>
      current.map((item) =>
        ids.has(item.id) ? { ...item, status: 'waiting', options, result: undefined, error: undefined } : item,
      ),
    )

    // One at a time: encoding is CPU and memory heavy.
    for (const [index, item] of batch.entries()) {
      if (removedIds.current.has(item.id)) continue
      setProgress({ current: index + 1, total: batch.length })
      patch(item.id, { status: 'converting' })
      try {
        const result = await desktopApi.convertImage(item.path, options.format, options.quality)
        patch(item.id, { status: 'done', result })
      } catch (error) {
        patch(item.id, { status: 'error', error: errorMessage(error, 'Conversione non riuscita') })
      }
    }
    setProgress(null)
  }

  return (
    <QueueContext.Provider
      value={{ items, options, setOptions, convertible, progress, notice, setNotice, addFiles, removeItem, clear, convert }}
    >
      {children}
    </QueueContext.Provider>
  )
}

export function useQueue() {
  const context = useContext(QueueContext)
  if (!context) throw new Error('useQueue must be used inside QueueProvider')
  return context
}
