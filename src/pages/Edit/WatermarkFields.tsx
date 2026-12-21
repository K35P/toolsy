import { PhotoIcon } from '@heroicons/react/24/outline'
import { desktopApi } from '@/api/desktop'
import ChoiceGroup from '@/components/ChoiceGroup'
import Slider from '@/components/Slider'
import { useMessages } from '@/i18n'
import { useEdit } from '@/tools/edit'
import { errorMessage, fileName, IMAGE_EXTENSIONS } from '@/utils/fileManager'

/** From left to right and from top to bottom. */
const POSITIONS = [0, 0.5, 1]

export default function WatermarkFields() {
  const t = useMessages()
  const { watermark, setWatermark, setNotice } = useEdit()
  const { kind, text, dark, logoPath, size, opacity, x, y } = watermark
  const update = (changes: Partial<typeof watermark>) => setWatermark({ ...watermark, ...changes })

  const chooseLogo = async () => {
    try {
      const [path] = await desktopApi.selectFiles(t.common.images, IMAGE_EXTENSIONS, false)
      if (path) update({ logoPath: path })
    } catch (error) {
      setNotice(errorMessage(error, t.failures.chooseFiles))
    }
  }

  return (
    <>
      <ChoiceGroup
        name="watermark-kind"
        label={t.edit.watermark}
        choices={[
          { value: 'none', label: t.edit.none },
          { value: 'text', label: t.edit.text },
          { value: 'logo', label: t.edit.logo },
        ]}
        value={kind}
        onChange={(value) => update({ kind: value })}
        span={() => 2}
      />

      {kind === 'none' ? (
        <p className="mt-3 text-xs text-muted">{t.edit.noneHint}</p>
      ) : (
        <div className="mt-3 space-y-4">
          {kind === 'text' ? (
            <div className="flex gap-2">
              <input
                aria-label={t.edit.textLabel}
                placeholder={t.edit.textPlaceholder}
                maxLength={80}
                value={text}
                onChange={(event) => update({ text: event.target.value })}
                className="field min-w-0 flex-1"
              />
              <button
                onClick={() => update({ dark: !dark })}
                aria-label={dark ? t.edit.darkText : t.edit.lightText}
                title={dark ? t.edit.darkText : t.edit.lightText}
                className="field grid w-11 shrink-0 place-items-center"
              >
                <span className={`size-5 rounded-full border border-muted ${dark ? 'bg-[#0c0d10]' : 'bg-white'}`} />
              </button>
            </div>
          ) : (
            <button onClick={chooseLogo} title={logoPath || undefined} className="btn-soft w-full">
              <PhotoIcon className="size-4 shrink-0" />
              <span className="truncate">{logoPath ? fileName(logoPath) : t.edit.chooseLogo}</span>
            </button>
          )}

          <Slider label={t.edit.size} min={5} value={size} onChange={(value) => update({ size: value })} />
          <Slider label={t.edit.opacity} min={5} value={opacity} onChange={(value) => update({ opacity: value })} />

          <div className="flex items-center justify-between">
            <span className="font-semibold">{t.edit.position}</span>
            <div role="radiogroup" aria-label={t.edit.position} className="grid grid-cols-3 gap-1 rounded-xl border border-line bg-surface/80 p-1.5">
              {POSITIONS.map((rowValue, row) =>
                POSITIONS.map((columnValue, column) => {
                  const name = `${t.edit.rows[row]}, ${t.edit.columns[column]}`
                  return (
                    <label key={name} title={name} className="cursor-pointer">
                      <input
                        type="radio"
                        name="watermark-position"
                        aria-label={name}
                        checked={x === columnValue && y === rowValue}
                        onChange={() => update({ x: columnValue, y: rowValue })}
                        className="peer sr-only"
                      />
                      <span className="block h-4 w-6 rounded bg-line transition-colors hover:bg-mint-300 peer-checked:bg-mint-500 peer-focus-visible:ring-2 peer-focus-visible:ring-mint-500 peer-focus-visible:ring-offset-1" />
                    </label>
                  )
                }),
              )}
            </div>
          </div>
        </div>
      )}
    </>
  )
}
