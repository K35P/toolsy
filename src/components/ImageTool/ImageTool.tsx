import type { ReactNode } from 'react'
import { desktopApi } from '@/api/desktop'
import DropZone from '@/components/DropZone'
import RunButton from '@/components/RunButton'
import UnlockDialog from '@/components/UnlockDialog'
import { useMessages } from '@/i18n'
import type { ImageQueue, QueueItem } from '@/tools/createImageQueue'
import { errorMessage, formatList } from '@/utils/fileManager'
import { useShortcuts } from '@/utils/platform'
import FileList from './FileList'
import RecentStrip from './RecentStrip'

interface ImageToolProps<Options> {
  title: string
  /** Label of the main button. */
  action: string
  /** The same, with more than one file. */
  actionMany: (count: number) => string
  /** Accepted formats, as shown to the user. */
  formats: string[]
  queue: ImageQueue<Options>
  /** Shown below each file of the list. */
  renderDetails?: (item: QueueItem<unknown>) => ReactNode
  /** Option fields, disabled while files are being processed. */
  children: ReactNode
}

/** Page layout shared by the tools that turn each file into another one. */
export default function ImageTool<Options>({
  title,
  action,
  actionMany,
  formats,
  queue,
  renderDetails,
  children,
}: ImageToolProps<Options>) {
  const t = useMessages()
  const { items, pending, progress, notice, setNotice, addFiles, run } = queue

  const acceptsPdf = queue.extensions.includes('pdf')

  const chooseFiles = async () => {
    try {
      const paths = await desktopApi.selectFiles(acceptsPdf ? t.common.files : t.common.images, queue.extensions)
      if (paths.length > 0) addFiles(paths)
    } catch (error) {
      setNotice(errorMessage(error, t.failures.chooseFiles))
    }
  }

  useShortcuts({ o: chooseFiles, Enter: run })

  const isFinished = items.length > 0 && items.every((item) => item.status === 'done')
  const label = progress
    ? t.common.running(progress.current, progress.total)
    : pending.length > 1
      ? actionMany(pending.length)
      : pending[0]?.status === 'error'
        ? t.common.retry
        : action

  return (
    <div className="flex h-full min-h-[520px] flex-col">
      <h1 className="page-title mb-5">{title}</h1>
      <div className="flex min-h-0 flex-1 gap-5">
        <div className="flex min-h-0 min-w-0 flex-1 flex-col">
          {items.length === 0 ? (
            <DropZone
              title={acceptsPdf ? t.pdf.dropFiles : t.common.dropImages}
              subtitle={formatList(formats)}
              cards={['JPG', acceptsPdf ? 'PDF' : 'WEBP', 'PNG']}
              onChoose={chooseFiles}
            />
          ) : (
            <FileList queue={queue} onChoose={chooseFiles} renderDetails={renderDetails} />
          )}
          {notice && <p role="alert" className="mt-3 whitespace-pre-line px-1 text-danger">{notice}</p>}
          {items.length === 0 && <RecentStrip onError={setNotice} />}
        </div>

        <section aria-label={t.common.options} className="card w-64 shrink-0 self-start p-5">
          <fieldset disabled={progress !== null}>{children}</fieldset>
          <RunButton
            label={label}
            onClick={run}
            disabled={pending.length === 0}
            progress={progress && (progress.current - 1) / progress.total}
          />
          {isFinished && pending.length === 0 && (
            <p className="text-balance mt-2.5 text-center text-xs text-muted">{t.common.finished}</p>
          )}
        </section>
      </div>
      {queue.lockedFile && (
        <UnlockDialog
          key={queue.lockedFile}
          path={queue.lockedFile}
          onUnlock={queue.unlock}
          onSkip={queue.skipLocked}
        />
      )}
    </div>
  )
}
