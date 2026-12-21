import { FolderOpenIcon, MagnifyingGlassIcon, PhotoIcon, TrashIcon } from '@heroicons/react/24/outline'
import { useEffect, useState } from 'react'
import { Link } from 'react-router'
import { desktopApi } from '@/api/desktop'
import Thumbnail from '@/components/Thumbnail'
import { messages, useMessages } from '@/i18n'
import type { ConvertedFileInfo } from '@/types/desktop-api'
import { errorMessage, formatFileSize, formatRelativeTime, sortFiles, type SortKey } from '@/utils/fileManager'

export default function MyFiles() {
  const t = useMessages()
  const [files, setFiles] = useState<ConvertedFileInfo[] | null>(null)
  const [error, setError] = useState('')
  const [search, setSearch] = useState('')
  const [sortBy, setSortBy] = useState<SortKey>('modified')

  // Runs a desktop call and shows its failure instead of only logging it.
  const run = async (action: () => Promise<unknown>, fallback: string) => {
    setError('')
    try {
      await action()
    } catch (actionError) {
      setError(errorMessage(actionError, fallback))
    }
  }

  const loadFiles = async () => {
    const all = await desktopApi.getConvertedFiles()
    setFiles(all.filter((file) => !file.name.startsWith('.')))
  }

  useEffect(() => {
    // The folder can change outside the app, so reload when the window is used again.
    const load = () => void run(loadFiles, messages().failures.loadFiles)
    load()
    window.addEventListener('focus', load)
    return () => window.removeEventListener('focus', load)
  }, [])

  const deleteFile = (path: string) =>
    run(async () => {
      if (!(await desktopApi.confirmDelete(t.files.confirmDelete))) return
      await desktopApi.deleteConvertedFile(path)
      await loadFiles()
    }, t.failures.deleteFile)

  const query = search.trim().toLowerCase()
  const visible = sortFiles((files ?? []).filter((file) => file.name.toLowerCase().includes(query)), sortBy)

  return (
    <div className="flex min-h-full flex-col pb-1">
      <header className="mb-5 flex items-center justify-between gap-4">
        <h1 className="page-title">
          {t.nav.files} {files && files.length > 0 && <span className="font-normal text-muted">{files.length}</span>}
        </h1>
        <button onClick={() => run(desktopApi.openConversionsFolder, t.failures.openFolder)} className="btn-soft">
          <FolderOpenIcon className="size-5" /> {t.common.openFolder}
        </button>
      </header>

      {files && files.length > 0 && (
        <div className="mb-4 flex gap-3">
          <div className="relative flex-1">
            <MagnifyingGlassIcon className="pointer-events-none absolute left-3 top-1/2 size-4 -translate-y-1/2 text-muted" />
            <input
              type="search"
              aria-label={t.files.search}
              placeholder={t.files.searchPlaceholder}
              value={search}
              onChange={(event) => setSearch(event.target.value)}
              className="field w-full pl-9"
            />
          </div>
          <select aria-label={t.files.sort} value={sortBy} onChange={(event) => setSortBy(event.target.value as SortKey)} className="field select">
            <option value="modified">{t.files.newest}</option>
            <option value="name">{t.files.name}</option>
            <option value="size">{t.files.largest}</option>
          </select>
        </div>
      )}

      {error && <p role="alert" className="mb-4 px-1 text-danger">{error}</p>}

      {files && visible.length === 0 && (
        <div className="grid flex-1 place-content-center justify-items-center gap-3 py-16 text-center text-muted">
          <PhotoIcon className="size-12 opacity-40" />
          {query ? (
            <p>{t.files.noResults(search.trim())}</p>
          ) : (
            <>
              <p>{t.files.empty}</p>
              <Link to="/" className="btn-primary">{t.files.start}</Link>
            </>
          )}
        </div>
      )}

      <ul className="grid grid-cols-[repeat(auto-fill,minmax(180px,1fr))] gap-4">
        {visible.map((file) => (
          <li key={file.path} className="group relative min-w-0">
            <button
              onClick={() => run(() => desktopApi.openConvertedFile(file.path), t.failures.openFile)}
              title={t.common.openFile(file.name)}
              className="card block w-full overflow-hidden p-1.5 text-left transition hover:-translate-y-0.5 hover:bg-surface"
            >
              <Thumbnail
                path={file.path}
                version={file.modified.getTime()}
                isDirectory={file.isDirectory}
                className="aspect-[4/3] w-full rounded-[14px]"
              />
              <span className="block px-2 pb-1.5 pt-2.5">
                <span className="block truncate font-medium">{file.name}</span>
                <span className="block truncate text-xs text-muted">
                  {!file.isDirectory && `${formatFileSize(file.size)} · `}
                  {formatRelativeTime(file.modified)}
                </span>
              </span>
            </button>
            {!file.isDirectory && (
              <button
                onClick={() => deleteFile(file.path)}
                aria-label={t.files.deleteFile(file.name)}
                title={t.files.delete}
                className="absolute right-3 top-3 grid size-8 place-items-center rounded-lg bg-surface/90 text-ink opacity-0 shadow transition hover:text-danger focus-visible:opacity-100 group-hover:opacity-100"
              >
                <TrashIcon className="size-4" />
              </button>
            )}
          </li>
        ))}
      </ul>
    </div>
  )
}
