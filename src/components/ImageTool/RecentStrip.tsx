import { ArrowRightIcon } from '@heroicons/react/24/outline'
import { useEffect, useState } from 'react'
import { Link } from 'react-router'
import { desktopApi } from '@/api/desktop'
import Thumbnail from '@/components/Thumbnail'
import type { ConvertedFileInfo } from '@/types/desktop-api'
import { errorMessage, formatRelativeTime, isPdf, isSupportedImage } from '@/utils/fileManager'

export default function RecentStrip({ onError }: { onError: (message: string) => void }) {
  const [files, setFiles] = useState<ConvertedFileInfo[]>([])

  useEffect(() => {
    let active = true
    desktopApi
      .getConvertedFiles()
      .then((all) => {
        const previewable = all.filter(({ name, isDirectory }) => !isDirectory && (isSupportedImage(name) || isPdf(name)))
        if (active) setFiles(previewable.slice(0, 4))
      })
      .catch((error) => console.error('Errore nel caricare i file recenti:', error))
    return () => {
      active = false
    }
  }, [])

  if (files.length === 0) return null

  return (
    <section aria-label="File recenti" className="mt-5">
      <div className="mb-2 flex items-center justify-between px-1">
        <h2 className="font-semibold">Recenti</h2>
        <Link to="/files" className="flex items-center gap-1.5 rounded text-xs text-muted hover:text-ink">
          Vedi tutti <ArrowRightIcon className="size-3.5" />
        </Link>
      </div>
      <ul className="grid grid-cols-4 gap-3">
        {files.map((file) => (
          <li key={file.path} className="min-w-0">
            <button
              onClick={() =>
                desktopApi.openConvertedFile(file.path).catch((error) => onError(errorMessage(error, 'Impossibile aprire il file.')))
              }
              title={`Apri ${file.name}`}
              className="card flex w-full items-center gap-2.5 rounded-2xl p-2 text-left transition-colors hover:bg-white"
            >
              <Thumbnail path={file.path} version={file.modified.getTime()} className="size-10 rounded-lg" />
              <span className="min-w-0">
                <span className="block truncate text-xs font-medium">{file.name}</span>
                <span className="block truncate text-xs text-muted">{formatRelativeTime(file.modified)}</span>
              </span>
            </button>
          </li>
        ))}
      </ul>
    </section>
  )
}
