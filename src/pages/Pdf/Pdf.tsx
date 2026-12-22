import { ArrowUturnRightIcon, FolderOpenIcon, PlusIcon } from '@heroicons/react/24/outline'
import { desktopApi } from '@/api/desktop'
import ChoiceGroup from '@/components/ChoiceGroup'
import DropZone from '@/components/DropZone'
import PasswordField from '@/components/PasswordField'
import RunButton from '@/components/RunButton'
import UnlockDialog from '@/components/UnlockDialog'
import { useMessages } from '@/i18n'
import { usePdf, type PdfOptions } from '@/tools/pdf'
import { errorMessage, IMAGE_EXTENSIONS } from '@/utils/fileManager'
import { useShortcuts } from '@/utils/platform'
import PageGrid from './PageGrid'

export default function Pdf() {
  const t = useMessages()
  const pdf = usePdf()
  const { pages, options, setOptions, progress, output, notice, setNotice } = pdf
  const hint = { single: t.pdf.singleHint, pages: t.pdf.manyHint, images: t.pdf.imagesHint }[options.kind]
  const isEmpty = pages.length === 0 && !pdf.isLoading
  const isBusy = progress !== null

  const chooseFiles = async () => {
    try {
      const paths = await desktopApi.selectFiles(t.pdf.files, ['pdf', ...IMAGE_EXTENSIONS])
      if (paths.length > 0) await pdf.addFiles(paths)
    } catch (error) {
      setNotice(errorMessage(error, t.failures.chooseFiles))
    }
  }

  useShortcuts({ o: chooseFiles, Enter: pdf.save })

  const openOutput = () =>
    output &&
    desktopApi
      .openConvertedFile(output.path)
      .catch((error) => setNotice(errorMessage(error, t.failures.openFile)))

  return (
    <div className="flex h-full min-h-[520px] flex-col">
      <h1 className="page-title mb-5">PDF</h1>
      <div className="flex min-h-0 flex-1 gap-5">
        <div className="flex min-h-0 min-w-0 flex-1 flex-col">
          {isEmpty ? (
            <DropZone
              title={t.pdf.dropFiles}
              subtitle={t.pdf.subtitle}
              cards={['JPG', 'PDF', 'PNG']}
              onChoose={chooseFiles}
            />
          ) : (
            <section aria-label={t.pdf.pages} className="card flex min-h-0 flex-1 flex-col overflow-hidden">
              <div className="flex items-center gap-2 border-b border-line px-5 py-3">
                <h2 className="flex-1 whitespace-nowrap font-semibold">
                  {pdf.isLoading ? t.common.opening : t.pdf.pageCount(pages.length)}
                </h2>
                <button onClick={pdf.clear} disabled={isBusy || pdf.isLoading} className="btn px-3 py-1.5 text-muted enabled:hover:text-ink">
                  {t.common.clear}
                </button>
                <button
                  onClick={() => pdf.rotatePages(pages.map((page) => page.id))}
                  disabled={isBusy}
                  title={t.pdf.rotateAll}
                  className="btn-soft px-3 py-1.5"
                >
                  <ArrowUturnRightIcon className="size-4" /> {t.common.rotate}
                </button>
                <button onClick={chooseFiles} disabled={isBusy} className="btn-soft px-3 py-1.5">
                  <PlusIcon className="size-4" /> {t.common.add}
                </button>
              </div>
              <PageGrid />
            </section>
          )}
          {notice && (
            <p role="alert" className="mt-3 max-h-24 overflow-y-auto whitespace-pre-line px-1 text-danger">
              {notice}
            </p>
          )}
        </div>

        <section aria-label={t.common.options} className="card w-64 shrink-0 self-start p-5">
          <fieldset disabled={isBusy}>
            <h2 className="mb-2.5 font-semibold">{t.pdf.create}</h2>
            <ChoiceGroup
              name="pdf-kind"
              label={t.pdf.create}
              choices={[
                { value: 'single', label: t.pdf.single },
                { value: 'pages', label: t.pdf.many },
                { value: 'images', label: t.common.images },
              ]}
              value={options.kind}
              onChange={(kind) => setOptions({ ...options, kind })}
              span={() => 2}
            />
            <p className="mt-2.5 min-h-12 text-xs text-muted">{hint}</p>

            {options.kind === 'images' && (
              <div className="mt-3 grid grid-cols-2 gap-2">
                <select
                  aria-label={t.common.format}
                  value={options.format}
                  onChange={(event) => setOptions({ ...options, format: event.target.value as PdfOptions['format'] })}
                  className="field select"
                >
                  <option value="jpeg">JPEG</option>
                  <option value="png">PNG</option>
                </select>
                <select
                  aria-label={t.pdf.resolution}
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
              <span className="mb-1.5 block text-xs text-muted">{t.pdf.name}</span>
              <input
                value={options.name}
                maxLength={120}
                placeholder={t.pdf.defaultName}
                onChange={(event) => setOptions({ ...options, name: event.target.value })}
                className="field w-full"
              />
            </label>

            {options.kind !== 'images' && (
              <div className="mt-3">
                <PasswordField
                  label={t.pdf.password}
                  value={options.password}
                  placeholder={t.pdf.noPassword}
                  onChange={(password) => setOptions({ ...options, password })}
                />
                {options.password && <p className="mt-2 text-xs text-muted">{t.pdf.passwordHint}</p>}
                {/[^ -~]/.test(options.password) && (
                  <p className="mt-2 text-xs text-warn-700">{t.pdf.passwordSymbols}</p>
                )}
              </div>
            )}
          </fieldset>

          <RunButton
            label={isBusy ? t.pdf.creating : options.kind === 'images' ? t.pdf.createImages : t.pdf.createPdf}
            onClick={pdf.save}
            disabled={pages.length === 0 || pdf.isLoading}
            progress={progress}
          />
          {output && (
            <button onClick={openOutput} className="btn-mint mt-2 w-full">
              <FolderOpenIcon className="size-4" /> {options.kind === 'single' ? t.pdf.openPdf : t.common.openFolder}
            </button>
          )}
        </section>
      </div>
      {pdf.lockedFile && (
        <UnlockDialog key={pdf.lockedFile} path={pdf.lockedFile} onUnlock={pdf.unlock} onSkip={pdf.skipLocked} />
      )}
    </div>
  )
}
