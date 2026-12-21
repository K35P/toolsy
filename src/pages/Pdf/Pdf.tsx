import { ArrowUturnRightIcon, FolderOpenIcon, PlusIcon } from '@heroicons/react/24/outline'
import { desktopApi } from '@/api/desktop'
import ChoiceGroup from '@/components/ChoiceGroup'
import DropZone from '@/components/DropZone'
import RunButton from '@/components/RunButton'
import { usePdf, type PdfOptions } from '@/tools/pdf'
import { errorMessage, IMAGE_EXTENSIONS } from '@/utils/fileManager'
import { useShortcuts } from '@/utils/platform'
import PageGrid from './PageGrid'

const HINTS: Record<PdfOptions['kind'], string> = {
  single: 'Tutte le pagine in un unico file. Segnalibri e campi compilabili non vengono mantenuti.',
  pages: 'Un PDF per ogni pagina, in una nuova cartella.',
  images: 'Un’immagine per ogni pagina, in una nuova cartella.',
}

export default function Pdf() {
  const pdf = usePdf()
  const { pages, options, setOptions, progress, output, notice, setNotice } = pdf
  const isEmpty = pages.length === 0 && !pdf.isLoading
  const isBusy = progress !== null

  const chooseFiles = async () => {
    try {
      const paths = await desktopApi.selectFiles('PDF e immagini', ['pdf', ...IMAGE_EXTENSIONS])
      if (paths.length > 0) await pdf.addFiles(paths)
    } catch (error) {
      setNotice(errorMessage(error, 'Impossibile aprire la selezione dei file.'))
    }
  }

  useShortcuts({ o: chooseFiles, Enter: pdf.save })

  const openOutput = () =>
    output &&
    desktopApi
      .openConvertedFile(output.path)
      .catch((error) => setNotice(errorMessage(error, 'Impossibile aprire il file.')))

  return (
    <div className="flex h-full min-h-[520px] flex-col">
      <h1 className="page-title mb-5">PDF</h1>
      <div className="flex min-h-0 flex-1 gap-5">
        <div className="flex min-h-0 min-w-0 flex-1 flex-col">
          {isEmpty ? (
            <DropZone
              title="Trascina qui PDF e immagini"
              subtitle="Unisci, riordina, ruota, estrai o dividi le pagine"
              cards={['JPG', 'PDF', 'PNG']}
              onChoose={chooseFiles}
            />
          ) : (
            <section aria-label="Pagine" className="card flex min-h-0 flex-1 flex-col overflow-hidden">
              <div className="flex items-center gap-2 border-b border-line px-5 py-3">
                <h2 className="flex-1 whitespace-nowrap font-semibold">
                  {pdf.isLoading ? 'Apertura…' : pages.length === 1 ? '1 pagina' : `${pages.length} pagine`}
                </h2>
                <button onClick={pdf.clear} disabled={isBusy || pdf.isLoading} className="btn px-3 py-1.5 text-muted enabled:hover:text-ink">
                  Svuota
                </button>
                <button
                  onClick={() => pdf.rotatePages(pages.map((page) => page.id))}
                  disabled={isBusy}
                  title="Ruota tutte le pagine"
                  className="btn-soft px-3 py-1.5"
                >
                  <ArrowUturnRightIcon className="size-4" /> Ruota
                </button>
                <button onClick={chooseFiles} disabled={isBusy} className="btn-soft px-3 py-1.5">
                  <PlusIcon className="size-4" /> Aggiungi
                </button>
              </div>
              <PageGrid />
            </section>
          )}
          {notice && (
            <p role="alert" className="mt-3 max-h-24 overflow-y-auto whitespace-pre-line px-1 text-red-700">
              {notice}
            </p>
          )}
        </div>

        <section aria-label="Opzioni" className="card w-64 shrink-0 self-start p-5">
          <fieldset disabled={isBusy}>
            <h2 className="mb-2.5 font-semibold">Crea</h2>
            <ChoiceGroup
              name="pdf-kind"
              label="Crea"
              choices={[
                { value: 'single', label: 'Un PDF' },
                { value: 'pages', label: 'Più PDF' },
                { value: 'images', label: 'Immagini' },
              ]}
              value={options.kind}
              onChange={(kind) => setOptions({ ...options, kind })}
              span={() => 2}
            />
            <p className="mt-2.5 min-h-12 text-xs text-muted">{HINTS[options.kind]}</p>

            {options.kind === 'images' && (
              <div className="mt-3 grid grid-cols-2 gap-2">
                <select
                  aria-label="Formato"
                  value={options.format}
                  onChange={(event) => setOptions({ ...options, format: event.target.value as PdfOptions['format'] })}
                  className="field select"
                >
                  <option value="jpeg">JPEG</option>
                  <option value="png">PNG</option>
                </select>
                <select
                  aria-label="Risoluzione"
                  value={options.dpi}
                  onChange={(event) => setOptions({ ...options, dpi: Number(event.target.value) as PdfOptions['dpi'] })}
                  className="field select"
                >
                  <option value={150}>150 DPI</option>
                  <option value={300}>300 DPI</option>
                </select>
              </div>
            )}

            <label className="mt-3 block">
              <span className="mb-1.5 block text-xs text-muted">Nome</span>
              <input
                value={options.name}
                maxLength={120}
                placeholder="Documento"
                onChange={(event) => setOptions({ ...options, name: event.target.value })}
                className="field w-full"
              />
            </label>
          </fieldset>

          <RunButton
            label={isBusy ? 'Creazione…' : options.kind === 'images' ? 'Crea immagini' : 'Crea PDF'}
            onClick={pdf.save}
            disabled={pages.length === 0 || pdf.isLoading}
            progress={progress}
          />
          {output && (
            <button onClick={openOutput} className="btn-mint mt-2 w-full">
              <FolderOpenIcon className="size-4" /> {options.kind === 'single' ? 'Apri il PDF' : 'Apri la cartella'}
            </button>
          )}
        </section>
      </div>
    </div>
  )
}
