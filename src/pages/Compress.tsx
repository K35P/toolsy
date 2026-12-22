import ChoiceGroup from '@/components/ChoiceGroup'
import ImageTool from '@/components/ImageTool/ImageTool'
import NumberField from '@/components/NumberField'
import QualitySlider from '@/components/QualitySlider'
import { useMessages } from '@/i18n'
import { useCompressQueue } from '@/tools/compress'

const SIZE_PRESETS = [
  { value: '200', label: '200 KB' },
  { value: '500', label: '500 KB' },
  { value: '1024', label: '1 MB' },
  { value: '2048', label: '2 MB' },
  { value: '5120', label: '5 MB' },
  { value: '10240', label: '10 MB' },
]

export default function Compress() {
  const t = useMessages()
  const queue = useCompressQueue()
  const { options, setOptions } = queue
  const preset = SIZE_PRESETS.find(({ value }) => Number(value) === options.maxKilobytes)

  return (
    <ImageTool title={t.compress.title} action={t.compress.run} actionMany={t.compress.runMany} formats={['JPEG', 'HEIC', 'PNG', 'WebP', 'AVIF', 'TIFF', 'PDF']} queue={queue}>
      <h2 className="mb-2.5 font-semibold">{t.compress.by}</h2>
      <ChoiceGroup
        name="compress-mode"
        label={t.compress.by}
        choices={[
          { value: 'quality', label: t.common.quality },
          { value: 'size', label: t.compress.maxSize },
        ]}
        value={options.mode}
        onChange={(mode) => setOptions({ ...options, mode })}
      />

      <div className="mt-5 min-h-32">
        {options.mode === 'quality' ? (
          <>
            <QualitySlider value={options.quality} onChange={(quality) => setOptions({ ...options, quality })} />
            <p className="mt-3 text-xs text-muted">
              {options.quality === 100
                ? t.compress.lossless
                : t.compress.qualityHint}
            </p>
          </>
        ) : (
          <>
            <NumberField
              label={t.compress.maxSize}
              unit="KB"
              value={options.maxKilobytes}
              onChange={(maxKilobytes) => setOptions({ ...options, maxKilobytes })}
            />
            <div className="mt-2">
              <ChoiceGroup
                name="compress-size"
                label={t.compress.commonSizes}
                choices={SIZE_PRESETS}
                value={preset?.value ?? null}
                onChange={(value) => setOptions({ ...options, maxKilobytes: Number(value) })}
                span={() => 2}
              />
            </div>
            <p className="mt-3 text-xs text-muted">{t.compress.sizeHint}</p>
          </>
        )}
      </div>
    </ImageTool>
  )
}
