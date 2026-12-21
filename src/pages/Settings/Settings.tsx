import { ArrowTopRightOnSquareIcon, FolderIcon } from '@heroicons/react/24/outline'
import { useState } from 'react'
import { desktopApi } from '@/api/desktop'
import Logo from '@/components/Logo'
import { useGlobalContext } from '@/context/GlobalContext'
import { errorMessage } from '@/utils/fileManager'

export default function Settings() {
  const { outputPath, saveOutputPath } = useGlobalContext()
  const [error, setError] = useState('')

  const run = async (action: () => Promise<unknown>) => {
    setError('')
    try {
      await action()
    } catch (actionError) {
      setError(errorMessage(actionError, 'Operazione non riuscita.'))
    }
  }

  const changeFolder = () =>
    run(async () => {
      const { canceled, filePaths } = await desktopApi.selectOutputFolder()
      if (!canceled && filePaths[0]) await saveOutputPath(filePaths[0])
    })

  return (
    <div className="max-w-2xl">
      <h1 className="page-title mb-5">Impostazioni</h1>

      <section className="card p-5">
        <h2 className="font-semibold">Cartella di destinazione</h2>
        <p className="mt-0.5 text-muted">Qui vengono salvate le immagini convertite.</p>
        <div className="mt-4 flex items-center gap-3 rounded-2xl border border-line bg-white/80 p-2 pl-4">
          <FolderIcon className="size-5 shrink-0 text-mint-600" />
          <span className="min-w-0 flex-1 truncate" title={outputPath || undefined}>
            {outputPath || 'Scrivania / Toolsy Conversions'}
          </span>
          {outputPath && (
            <button onClick={() => run(() => saveOutputPath(''))} className="btn px-3 py-2 text-muted enabled:hover:text-ink">
              Ripristina
            </button>
          )}
          <button onClick={changeFolder} className="btn-mint px-3 py-2">Cambia…</button>
        </div>
        {error && <p role="alert" className="mt-3 text-red-700">{error}</p>}
      </section>

      <section className="card mt-5 flex items-center gap-4 p-5">
        <Logo />
        <div className="flex-1">
          <h2 className="font-semibold">Toolsy {__APP_VERSION__}</h2>
          <p className="text-muted">Gratuito, open source e senza pubblicità.</p>
        </div>
        <button onClick={() => run(() => desktopApi.openExternal('https://github.com/K35P/toolsy'))} className="btn-soft">
          GitHub <ArrowTopRightOnSquareIcon className="size-4" />
        </button>
      </section>
    </div>
  )
}
