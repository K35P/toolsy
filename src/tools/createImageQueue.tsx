import { createContext, useContext, useRef, useState, type ReactNode } from 'react'
import { messages } from '@/i18n'
import type { ConversionResult } from '@/types/desktop-api'
import { errorMessage, fileExtension, fileName } from '@/utils/fileManager'

export interface QueueItem<Options> {
  id: number
  path: string
  status: 'ready' | 'waiting' | 'running' | 'done' | 'error'
  /** Options of the last run, to tell whether it is worth repeating. */
  options?: Options
  result?: ConversionResult
  error?: string
}

export interface ImageQueue<Options> {
  extensions: string[]
  items: QueueItem<Options>[]
  options: Options
  setOptions: (options: Options) => void
  /** Files that would be processed with the current options. */
  pending: QueueItem<Options>[]
  /** Position in the running batch, or null when idle. */
  progress: { current: number; total: number } | null
  notice: string
  setNotice: (notice: string) => void
  addFiles: (paths: string[]) => void
  /** Protected file waiting for its password. */
  lockedFile: string | undefined
  /** Returns the error to show, if any. */
  unlock: (password: string) => Promise<string | null>
  skipLocked: () => void
  removeItem: (id: number) => void
  clear: () => void
  run: () => Promise<void>
}

interface ToolDefinition<Options> {
  storageKey: string
  /** Accepted input files. */
  extensions: string[]
  defaults: Options
  /** Guards against options saved by another version of the app. */
  isValid: (options: Options) => boolean
  isSameOutput: (a: Options, b: Options) => boolean
  /** Checks a file before it is added. Rejects with `pdfProtected` when it needs a password. */
  prepare?: (path: string, password?: string) => Promise<void>
  process: (path: string, options: Options) => Promise<ConversionResult>
}

function loadOptions<Options>({ storageKey, defaults, isValid }: ToolDefinition<Options>): Options {
  try {
    const saved = { ...defaults, ...JSON.parse(localStorage.getItem(storageKey) ?? '') }
    if (isValid(saved)) return saved
  } catch {
    // Nothing saved yet, or not readable.
  }
  return defaults
}

/** File list, options and batch processing of a tool that turns each image into one file. */
export function createImageQueue<Options>(definition: ToolDefinition<Options>) {
  const QueueContext = createContext<ImageQueue<Options> | null>(null)
  const isSupported = (path: string) => definition.extensions.includes(fileExtension(path))

  function Provider({ children }: { children: ReactNode }) {
    const [items, setItems] = useState<QueueItem<Options>[]>([])
    const [options, setOptionsState] = useState(() => loadOptions(definition))
    const [progress, setProgress] = useState<ImageQueue<Options>['progress']>(null)
    const [notice, setNotice] = useState('')
    const [locked, setLocked] = useState<string[]>([])
    const nextId = useRef(1)
    const removedIds = useRef(new Set<number>())

    const pending = definition.isValid(options)
      ? items.filter(
          (item) =>
            item.status === 'ready' ||
            item.status === 'error' ||
            (item.status === 'done' && item.options && !definition.isSameOutput(item.options, options)),
        )
      : []

    const setOptions = (newOptions: Options) => {
      setOptionsState(newOptions)
      localStorage.setItem(definition.storageKey, JSON.stringify(newOptions))
    }

    const patch = (id: number, changes: Partial<QueueItem<Options>>) =>
      setItems((current) => current.map((item) => (item.id === id ? { ...item, ...changes } : item)))

    const enqueue = (paths: string[]) => {
      const added = paths.map((path): QueueItem<Options> => ({ id: nextId.current++, path, status: 'ready' }))
      setItems((current) => {
        const queued = new Set(current.map((item) => item.path))
        return [...current, ...added.filter((item) => !queued.has(item.path))]
      })
    }

    const addFiles = async (paths: string[]) => {
      const supported = [...new Set(paths.filter(isSupported))]
      const rejected = paths.filter((path) => !isSupported(path)).length
      const problems = rejected === 0 ? [] : [messages().common.ignored(rejected)]
      setNotice(problems.join('\n'))
      const { prepare } = definition
      if (!prepare) return enqueue(supported)

      for (const path of supported) {
        try {
          await prepare(path)
          enqueue([path])
        } catch (error) {
          if (error === 'pdfProtected') {
            setLocked((current) => (current.includes(path) ? current : [...current, path]))
            continue
          }
          problems.push(`${fileName(path)}: ${errorMessage(error, messages().errors.fileUnreadable)}`)
          setNotice(problems.join('\n'))
        }
      }
    }

    const skipLocked = () => setLocked((current) => current.slice(1))

    const unlock = async (password: string) => {
      const [path] = locked
      try {
        await definition.prepare?.(path, password)
        enqueue([path])
        skipLocked()
        return null
      } catch (error) {
        return errorMessage(error, messages().errors.fileUnreadable)
      }
    }

    const removeItem = (id: number) => {
      removedIds.current.add(id)
      setItems((current) => current.filter((item) => item.id !== id))
    }

    const clear = () => {
      setItems([])
      setNotice('')
    }

    const run = async () => {
      if (progress || pending.length === 0) return
      const ids = new Set(pending.map((item) => item.id))
      setNotice('')
      setItems((current) =>
        current.map((item) =>
          ids.has(item.id) ? { ...item, status: 'waiting', options, result: undefined, error: undefined } : item,
        ),
      )

      // One at a time: encoding is CPU and memory heavy.
      for (const [index, item] of pending.entries()) {
        if (removedIds.current.has(item.id)) continue
        setProgress({ current: index + 1, total: pending.length })
        patch(item.id, { status: 'running' })
        try {
          patch(item.id, { status: 'done', result: await definition.process(item.path, options) })
        } catch (error) {
          patch(item.id, { status: 'error', error: errorMessage(error, messages().failures.generic) })
        }
      }
      setProgress(null)
    }

    return (
      <QueueContext.Provider
        value={{
          extensions: definition.extensions,
          items,
          options,
          setOptions,
          pending,
          progress,
          notice,
          setNotice,
          addFiles,
          lockedFile: locked[0],
          unlock,
          skipLocked,
          removeItem,
          clear,
          run,
        }}
      >
        {children}
      </QueueContext.Provider>
    )
  }

  function useQueue() {
    const queue = useContext(QueueContext)
    if (!queue) throw new Error(`Missing provider for ${definition.storageKey}`)
    return queue
  }

  return { Provider, useQueue }
}
