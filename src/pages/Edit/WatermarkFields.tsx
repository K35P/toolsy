import { PhotoIcon } from '@heroicons/react/24/outline'
import { desktopApi } from '@/api/desktop'
import ChoiceGroup from '@/components/ChoiceGroup'
import Slider from '@/components/Slider'
import { useEdit } from '@/tools/edit'
import { errorMessage, fileName, IMAGE_EXTENSIONS } from '@/utils/fileManager'

const ROWS = [
  { value: 0, name: 'in alto' },
  { value: 0.5, name: 'al centro' },
  { value: 1, name: 'in basso' },
]
const COLUMNS = [
  { value: 0, name: 'a sinistra' },
  { value: 0.5, name: 'al centro' },
  { value: 1, name: 'a destra' },
]

export default function WatermarkFields() {
  const { watermark, setWatermark, setNotice } = useEdit()
  const { kind, text, dark, logoPath, size, opacity, x, y } = watermark
  const update = (changes: Partial<typeof watermark>) => setWatermark({ ...watermark, ...changes })

  const chooseLogo = async () => {
    try {
      const [path] = await desktopApi.selectFiles('Immagini', IMAGE_EXTENSIONS, false)
      if (path) update({ logoPath: path })
    } catch (error) {
      setNotice(errorMessage(error, 'Impossibile aprire la selezione dei file.'))
    }
  }

  return (
    <>
      <ChoiceGroup
        name="watermark-kind"
        label="Filigrana"
        choices={[
          { value: 'none', label: 'Nessuna' },
          { value: 'text', label: 'Testo' },
          { value: 'logo', label: 'Logo' },
        ]}
        value={kind}
        onChange={(value) => update({ kind: value })}
        span={() => 2}
      />

      {kind === 'none' ? (
        <p className="mt-3 text-xs text-muted">Aggiungi la tua firma o un logo a tutte le immagini.</p>
      ) : (
        <div className="mt-3 space-y-4">
          {kind === 'text' ? (
            <div className="flex gap-2">
              <input
                aria-label="Testo della filigrana"
                placeholder="© Il tuo nome"
                maxLength={80}
                value={text}
                onChange={(event) => update({ text: event.target.value })}
                className="field min-w-0 flex-1"
              />
              <button
                onClick={() => update({ dark: !dark })}
                aria-label={dark ? 'Testo scuro: passa al bianco' : 'Testo bianco: passa allo scuro'}
                title={dark ? 'Testo scuro' : 'Testo bianco'}
                className="field grid w-11 shrink-0 place-items-center"
              >
                <span className={`size-5 rounded-full border border-muted ${dark ? 'bg-ink' : 'bg-white'}`} />
              </button>
            </div>
          ) : (
            <button onClick={chooseLogo} title={logoPath || undefined} className="btn-soft w-full">
              <PhotoIcon className="size-4 shrink-0" />
              <span className="truncate">{logoPath ? fileName(logoPath) : 'Scegli il logo'}</span>
            </button>
          )}

          <Slider label="Grandezza" min={5} value={size} onChange={(value) => update({ size: value })} />
          <Slider label="Opacità" min={5} value={opacity} onChange={(value) => update({ opacity: value })} />

          <div className="flex items-center justify-between">
            <span className="font-semibold">Posizione</span>
            <div role="radiogroup" aria-label="Posizione" className="grid grid-cols-3 gap-1 rounded-xl border border-line bg-white/80 p-1.5">
              {ROWS.map((row) =>
                COLUMNS.map((column) => (
                  <label key={`${row.value} ${column.value}`} title={`${row.name}, ${column.name}`} className="cursor-pointer">
                    <input
                      type="radio"
                      name="watermark-position"
                      aria-label={`${row.name}, ${column.name}`}
                      checked={x === column.value && y === row.value}
                      onChange={() => update({ x: column.value, y: row.value })}
                      className="peer sr-only"
                    />
                    <span className="block h-4 w-6 rounded bg-line transition-colors hover:bg-mint-300 peer-checked:bg-mint-500 peer-focus-visible:ring-2 peer-focus-visible:ring-mint-500 peer-focus-visible:ring-offset-1" />
                  </label>
                )),
              )}
            </div>
          </div>
        </div>
      )}
    </>
  )
}
