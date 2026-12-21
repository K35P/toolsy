import type { CSSProperties } from 'react'
import { OUTPUT_FORMATS, useQueue, type OutputFormat } from '@/context/QueueContext'
import { shortcutKey } from '@/utils/platform'

const FORMAT_HINTS: Record<OutputFormat, string> = {
  jpeg: 'Compatibile ovunque, ideale per le foto.',
  png: 'Senza perdita, mantiene la trasparenza.',
  webp: 'Leggero, perfetto per il web.',
  avif: 'Il più leggero, ma più lento da creare.',
  tiff: 'Per la stampa e l’archiviazione.',
}

export default function OptionsPanel() {
  const { items, options, setOptions, convertible, progress, convert } = useQueue()
  const { format, quality } = options
  const isBusy = progress !== null

  const label = progress
    ? `Conversione ${progress.current} di ${progress.total}…`
    : convertible.length > 1
      ? `Converti ${convertible.length} immagini`
      : convertible[0]?.status === 'error'
        ? 'Riprova'
        : 'Converti'

  return (
    <section aria-label="Opzioni di conversione" className="card w-64 shrink-0 self-start p-5">
      <fieldset disabled={isBusy}>
        <legend className="mb-2.5 font-semibold">Converti in</legend>
        <div className="grid grid-cols-6 gap-2">
          {OUTPUT_FORMATS.map((name, index) => (
            <label key={name} className={`cursor-pointer ${index < 3 ? 'col-span-2' : 'col-span-3'}`}>
              <input
                type="radio"
                name="format"
                checked={format === name}
                onChange={() => setOptions({ format: name, quality })}
                className="peer sr-only"
              />
              <span className="grid h-10 place-items-center rounded-xl border border-line bg-white/80 text-xs font-semibold transition-colors hover:border-mint-500 peer-checked:border-mint-500 peer-checked:bg-mint-100 peer-checked:text-mint-700 peer-focus-visible:ring-2 peer-focus-visible:ring-mint-500 peer-disabled:opacity-50">
                {name.toUpperCase()}
              </span>
            </label>
          ))}
        </div>
        <p className="mt-2.5 min-h-8 text-xs text-muted">{FORMAT_HINTS[format]}</p>

        <div className={`mt-4 ${format === 'png' ? 'opacity-40' : ''}`}>
          <div className="flex justify-between">
            <label htmlFor="quality" className="font-semibold">Qualità</label>
            <output htmlFor="quality" className="tabular-nums">{format === 'png' ? 'Massima' : `${quality}%`}</output>
          </div>
          <input
            id="quality"
            type="range"
            min={1}
            max={100}
            disabled={format === 'png'}
            value={format === 'png' ? 100 : quality}
            onChange={(event) => setOptions({ format, quality: Number(event.target.value) })}
            style={{ '--value': `${format === 'png' ? 100 : ((quality - 1) / 99) * 100}%` } as CSSProperties}
            className="range mt-3 w-full"
          />
          <div className="mt-1.5 flex justify-between text-xs text-muted">
            <span>Più leggero</span>
            <span>Più nitido</span>
          </div>
        </div>
      </fieldset>

      <button
        onClick={convert}
        disabled={isBusy || convertible.length === 0}
        title={`${shortcutKey}↵`}
        className="btn-primary relative mt-5 w-full overflow-hidden"
      >
        {progress && (
          <span
            className="absolute inset-y-0 left-0 bg-white/25 transition-[width] duration-300"
            style={{ width: `${((progress.current - 1) / progress.total) * 100}%` }}
          />
        )}
        <span className="relative">{label}</span>
      </button>
      {!isBusy && items.length > 0 && convertible.length === 0 && (
        <p className="mt-2.5 text-center text-xs text-muted">Fatto! Cambia formato o qualità per riconvertire.</p>
      )}
    </section>
  )
}
