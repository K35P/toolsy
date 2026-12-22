import { CheckIcon, FolderOpenIcon, PlusIcon, XMarkIcon } from '@heroicons/react/24/outline'
import type { ReactNode } from 'react'
import { desktopApi } from '@/api/desktop'
import Thumbnail from '@/components/Thumbnail'
import { useMessages } from '@/i18n'
import type { ImageQueue, QueueItem } from '@/tools/createImageQueue'
import { errorMessage, fileExtension, fileName, formatFileSize, isPdf } from '@/utils/fileManager'

/** Size change in percent; negative when the new file is smaller. */
const sizeChange = ({ result }: QueueItem<unknown>) =>
  result && result.inputSize > 0 ? Math.round((result.outputSize / result.inputSize - 1) * 100) : 0

function Detail({ item }: { item: QueueItem<unknown> }) {
  const t = useMessages()
  const source = fileExtension(item.path).toUpperCase()

  switch (item.status) {
    case 'ready':
      return <span className="text-muted">{source}</span>
    case 'waiting':
      return <span className="text-muted">{source} · {t.queue.waiting}</span>
    case 'running':
      return <span className="text-mint-700">{source} · {t.queue.running}</span>
    case 'error':
      return <span title={item.error} className="block truncate text-danger">{item.error?.split(':')[0]}</span>
    case 'done': {
      const target = fileExtension(item.result!.path).toUpperCase()
      return (
        <span className="text-muted">
          {source === target ? source : `${source} → ${target}`} · {formatFileSize(item.result!.inputSize)} →{' '}
          {formatFileSize(item.result!.outputSize)}
        </span>
      )
    }
  }
}

interface FileListProps {
  queue: Omit<ImageQueue<unknown>, 'setOptions'>
  onChoose: () => void
  /** Shown below each file. */
  renderDetails?: (item: QueueItem<unknown>) => ReactNode
}

export default function FileList({ queue, onChoose, renderDetails }: FileListProps) {
  const t = useMessages()
  const { items, progress, removeItem, clear, setNotice } = queue

  const open = (action: Promise<unknown>) =>
    action.catch((error) => setNotice(errorMessage(error, t.failures.openFile)))

  return (
    <section aria-label={t.queue.label} className="card flex min-h-0 flex-1 flex-col overflow-hidden">
      <div className="flex items-center gap-2 border-b border-line px-5 py-3">
        <h2 className="flex-1 font-semibold">{items.some((item) => isPdf(item.path)) ? t.common.fileCount(items.length) : t.common.imageCount(items.length)}</h2>
        <button onClick={clear} disabled={progress !== null} className="btn px-3 py-1.5 text-muted enabled:hover:text-ink">
          {t.common.clear}
        </button>
        <button onClick={onChoose} className="btn-soft px-3 py-1.5">
          <PlusIcon className="size-4" /> {t.common.add}
        </button>
      </div>

      <ul className="min-h-0 flex-1 divide-y divide-line overflow-y-auto px-5">
        {items.map((item) => {
          const name = fileName(item.path)
          const change = sizeChange(item)
          return (
            <li key={item.id} className="relative py-3">
              <div className="flex items-center gap-3.5">
                <Thumbnail path={item.path} className="size-12 rounded-xl" />
                <div className="min-w-0 flex-1">
                  <p className="truncate font-medium" title={item.path}>{name}</p>
                  <p className="text-xs"><Detail item={item} /></p>
                </div>

                {item.status === 'done' && (
                  <>
                    <button
                      onClick={() => open(desktopApi.openConvertedFile(item.result!.path))}
                      className="btn-soft px-3 py-1.5"
                    >
                      {t.common.open}
                    </button>
                    <span
                      title={change < 0 ? t.queue.smaller : change > 0 ? t.queue.larger : t.queue.same}
                      className={`flex h-7 min-w-14 items-center justify-center gap-1 rounded-full px-2 text-xs font-semibold ${
                        change > 0 ? 'bg-warn-100 text-warn-700' : 'bg-mint-100 text-mint-700'
                      }`}
                    >
                      {change === 0 ? <CheckIcon aria-label={t.common.completed} className="size-4" /> : `${change > 0 ? '+' : '−'}${Math.abs(change)}%`}
                    </span>
                  </>
                )}
                <button
                  onClick={() => removeItem(item.id)}
                  disabled={item.status === 'running'}
                  aria-label={t.common.removeFile(name)}
                  title={t.common.remove}
                  className="btn-icon"
                >
                  <XMarkIcon className="size-4" />
                </button>
              </div>
              {renderDetails && <div className="pl-[62px]">{renderDetails(item)}</div>}

              {item.status === 'running' && (
                <div role="progressbar" aria-label={t.queue.runningFile(name)} className="absolute inset-x-0 bottom-0 h-0.5 overflow-hidden bg-mint-100">
                  <div className="h-full w-1/3 animate-[indeterminate_1.2s_linear_infinite] bg-mint-500" />
                </div>
              )}
            </li>
          )
        })}
      </ul>

      {items.some((item) => item.status === 'done') && (
        <div className="border-t border-line px-5 py-2.5">
          <button onClick={() => open(desktopApi.openConversionsFolder())} className="btn px-0 py-1 text-mint-700 enabled:hover:text-mint-600">
            <FolderOpenIcon className="size-4" /> {t.queue.openCreated}
          </button>
        </div>
      )}
    </section>
  )
}
