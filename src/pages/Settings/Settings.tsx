import { ArrowTopRightOnSquareIcon, FolderIcon } from '@heroicons/react/24/outline'
import { useEffect, useState } from 'react'
import { desktopApi } from '@/api/desktop'
import ChoiceGroup from '@/components/ChoiceGroup'
import Logo from '@/components/Logo'
import UpdateButton from '@/components/UpdateButton'
import { useGlobalContext } from '@/context/GlobalContext'
import { useUpdate } from '@/context/UpdateContext'
import { LANGUAGES, useMessages } from '@/i18n'
import { THEMES } from '@/theme'
import { errorMessage } from '@/utils/fileManager'

export default function Settings() {
  const t = useMessages()
  const {
    language,
    theme,
    saveLanguage,
    saveTheme,
    checksUpdates,
    saveChecksUpdates,
    outputPath,
    saveOutputPath,
  } = useGlobalContext()
  const update = useUpdate()
  const [version, setVersion] = useState('')
  const [error, setError] = useState('')

  const run = async (action: () => Promise<unknown>) => {
    setError('')
    try {
      await action()
    } catch (actionError) {
      setError(errorMessage(actionError, t.failures.generic))
    }
  }

  useEffect(() => {
    desktopApi.getVersion().then(setVersion, () => undefined)
  }, [])

  const changeFolder = () =>
    run(async () => {
      const { canceled, filePaths } = await desktopApi.selectOutputFolder()
      if (!canceled && filePaths[0]) await saveOutputPath(filePaths[0])
    })

  return (
    <div className="max-w-2xl">
      <h1 className="page-title mb-5">{t.nav.settings}</h1>

      {error && <p role="alert" className="mb-4 px-1 text-danger">{error}</p>}

      <section className="card grid grid-cols-2 gap-x-6 p-5">
        <h2 className="col-span-2 mb-3 font-semibold">{t.settings.appearance}</h2>
        <label>
          <span className="mb-1.5 block text-xs text-muted">{t.settings.language}</span>
          <select value={language} onChange={(event) => run(() => saveLanguage(event.target.value))} className="field select w-full">
            <option value="system">{t.settings.system}</option>
            {LANGUAGES.map(({ value, label }) => (
              <option key={value} value={value}>{label}</option>
            ))}
          </select>
        </label>
        <div>
          <p className="mb-1.5 text-xs text-muted">{t.settings.theme}</p>
          <ChoiceGroup
            name="theme"
            label={t.settings.theme}
            choices={THEMES.map((value) => ({ value, label: t.settings[value] }))}
            value={THEMES.find((value) => value === theme) ?? null}
            onChange={(value) => run(() => saveTheme(value))}
            span={() => 2}
          />
        </div>
      </section>

      <section className="card mt-5 p-5">
        <h2 className="font-semibold">{t.settings.folder}</h2>
        <p className="mt-0.5 text-muted">{t.settings.folderHint}</p>
        <div className="mt-4 flex items-center gap-3 rounded-2xl border border-line bg-surface/80 p-2 pl-4">
          <FolderIcon className="size-5 shrink-0 text-mint-600" />
          <span className="min-w-0 flex-1 truncate" title={outputPath || undefined}>
            {outputPath || t.settings.defaultFolder}
          </span>
          {outputPath && (
            <button onClick={() => run(() => saveOutputPath(''))} className="btn px-3 py-2 text-muted enabled:hover:text-ink">
              {t.common.reset}
            </button>
          )}
          <button onClick={changeFolder} className="btn-mint px-3 py-2">{t.settings.change}</button>
        </div>
      </section>

      <section className="card mt-5 p-5">
        <div className="flex items-center gap-4">
          <div className="min-w-0 flex-1">
            <h2 className="font-semibold">{t.updates.title}</h2>
            <p role="status" className="mt-0.5 text-muted">
              {update.status === 'ready'
                ? t.updates.readyHint
                : update.version
                  ? t.updates.available(update.version)
                  : update.status === 'current'
                    ? t.updates.current
                    : t.updates.hint}
            </p>
            {update.error && <p role="alert" className="mt-1 break-words text-xs text-danger">{update.error}</p>}
          </div>
          <UpdateButton />
        </div>
        <label className="mt-4 flex items-center gap-2">
          <input
            type="checkbox"
            checked={checksUpdates}
            onChange={(event) => run(() => saveChecksUpdates(event.target.checked))}
            className="size-4 accent-mint-600"
          />
          {t.updates.automatic}
        </label>
      </section>

      <section className="card mt-5 flex items-center gap-4 p-5">
        <Logo />
        <div className="flex-1">
          <h2 className="font-semibold">Toolsy {version}</h2>
          <p className="text-muted">{t.settings.about}</p>
        </div>
        <button onClick={() => run(() => desktopApi.openExternal('https://github.com/K35P/toolsy'))} className="btn-soft">
          GitHub <ArrowTopRightOnSquareIcon className="size-4" />
        </button>
      </section>
    </div>
  )
}
