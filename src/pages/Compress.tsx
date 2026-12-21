import ChoiceGroup from '@/components/ChoiceGroup'
import ImageTool from '@/components/ImageTool/ImageTool'
import NumberField from '@/components/NumberField'
import QualitySlider from '@/components/QualitySlider'
import { useCompressQueue } from '@/tools/compress'

const SIZE_PRESETS = [
  { value: '200', label: '200 KB' },
  { value: '500', label: '500 KB' },
  { value: '1024', label: '1 MB' },
]

export default function Compress() {
  const queue = useCompressQueue()
  const { options, setOptions } = queue
  const preset = SIZE_PRESETS.find(({ value }) => Number(value) === options.maxKilobytes)

  return (
    <ImageTool title="Comprimi immagini" action="Comprimi" formats="JPEG, PNG, WebP, AVIF o TIFF" queue={queue}>
      <h2 className="mb-2.5 font-semibold">Riduci in base a</h2>
      <ChoiceGroup
        name="compress-mode"
        label="Riduci in base a"
        choices={[
          { value: 'quality', label: 'Qualità' },
          { value: 'size', label: 'Peso massimo' },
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
                ? 'I PNG vengono compressi senza alcuna perdita.'
                : 'Il formato resta lo stesso, i metadati vengono rimossi.'}
            </p>
          </>
        ) : (
          <>
            <NumberField
              label="Peso massimo"
              unit="KB"
              value={options.maxKilobytes}
              onChange={(maxKilobytes) => setOptions({ ...options, maxKilobytes })}
            />
            <div className="mt-2">
              <ChoiceGroup
                name="compress-size"
                label="Pesi comuni"
                choices={SIZE_PRESETS}
                value={preset?.value ?? null}
                onChange={(value) => setOptions({ ...options, maxKilobytes: Number(value) })}
                span={() => 2}
              />
            </div>
            <p className="mt-3 text-xs text-muted">Se non è possibile arrivarci, ottieni il file più leggero.</p>
          </>
        )}
      </div>
    </ImageTool>
  )
}
