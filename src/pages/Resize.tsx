import ChoiceGroup from '@/components/ChoiceGroup'
import ImageTool from '@/components/ImageTool/ImageTool'
import NumberField from '@/components/NumberField'
import { useMessages } from '@/i18n'
import { useResizeQueue } from '@/tools/resize'

const SIZE_PRESETS = [
  { name: 'square', width: 1080, height: 1080 },
  { name: 'portrait', width: 1080, height: 1350 },
  { name: 'story', width: 1080, height: 1920 },
  { name: 'video', width: 1280, height: 720 },
  { name: 'Full HD', width: 1920, height: 1080 },
  { name: '4K', width: 3840, height: 2160 },
] as const

const PERCENT_PRESETS = ['25', '50', '75'].map((value) => ({ value, label: `${value}%` }))

export default function Resize() {
  const t = useMessages()
  const queue = useResizeQueue()
  const { options, setOptions } = queue
  const { mode, percent, width, height, crop, enlarge } = options
  const hasBothSides = width > 0 && height > 0
  const preset = SIZE_PRESETS.findIndex((item) => item.width === width && item.height === height)

  return (
    <ImageTool title={t.resize.title} action={t.resize.run} actionMany={t.resize.runMany} formats={['JPEG', 'HEIC', 'PNG', 'WebP', 'AVIF', 'TIFF']} queue={queue}>
      <h2 className="mb-2.5 font-semibold">{t.resize.by}</h2>
      <ChoiceGroup
        name="resize-mode"
        label={t.resize.by}
        choices={[
          { value: 'size', label: t.resize.pixels },
          { value: 'percent', label: t.resize.percent },
        ]}
        value={mode}
        onChange={(newMode) => setOptions({ ...options, mode: newMode })}
      />

      <div className="mt-5 min-h-52">
        {mode === 'percent' ? (
          <>
            <NumberField
              label={t.resize.percentLabel}
              unit="%"
              value={percent}
              onChange={(value) => setOptions({ ...options, percent: value })}
            />
            <div className="mt-2">
              <ChoiceGroup
                name="resize-percent"
                label={t.resize.commonPercents}
                choices={PERCENT_PRESETS}
                value={PERCENT_PRESETS.some(({ value }) => Number(value) === percent) ? String(percent) : null}
                onChange={(value) => setOptions({ ...options, percent: Number(value) })}
                span={() => 2}
              />
            </div>
          </>
        ) : (
          <>
            <select
              aria-label={t.resize.presets}
              value={preset}
              onChange={(event) => {
                const chosen = SIZE_PRESETS[Number(event.target.value)]
                if (chosen) setOptions({ ...options, width: chosen.width, height: chosen.height, crop: true })
              }}
              className="field select w-full"
            >
              <option value={-1}>{t.resize.custom}</option>
              {SIZE_PRESETS.map((item, index) => (
                <option key={item.name} value={index}>
                  {item.name === 'Full HD' || item.name === '4K' ? item.name : t.resize[item.name]} ({item.width}×{item.height})
                </option>
              ))}
            </select>
            <div className="mt-3 grid grid-cols-2 gap-2">
              <NumberField label={t.resize.width} unit="px" placeholder={t.resize.auto} value={width} onChange={(value) => setOptions({ ...options, width: value })} />
              <NumberField label={t.resize.height} unit="px" placeholder={t.resize.auto} value={height} onChange={(value) => setOptions({ ...options, height: value })} />
            </div>
            <div className="mt-3 space-y-2">
              {hasBothSides && (
                <label className="flex items-center gap-2">
                  <input
                    type="checkbox"
                    checked={crop}
                    onChange={(event) => setOptions({ ...options, crop: event.target.checked })}
                    className="size-4 accent-mint-600"
                  />
                  {t.resize.crop}
                </label>
              )}
              {!(hasBothSides && crop) && (
                <label className="flex items-center gap-2">
                  <input
                    type="checkbox"
                    checked={enlarge}
                    onChange={(event) => setOptions({ ...options, enlarge: event.target.checked })}
                    className="size-4 accent-mint-600"
                  />
                  {t.resize.enlarge}
                </label>
              )}
            </div>
            <p className="mt-3 text-xs text-muted">
              {hasBothSides && crop
                ? t.resize.cropHint
                : t.resize.keepHint}
            </p>
          </>
        )}
      </div>
    </ImageTool>
  )
}
