import ChoiceGroup from '@/components/ChoiceGroup'
import ImageTool from '@/components/ImageTool/ImageTool'
import QualitySlider from '@/components/QualitySlider'
import { useMessages } from '@/i18n'
import { hasQuality, isAlwaysOpaque, OUTPUT_FORMATS, useConvertQueue } from '@/tools/convert'

export default function Convert() {
  const t = useMessages()
  const queue = useConvertQueue()
  const { options, setOptions } = queue
  const isLossless = !hasQuality(options.format)

  return (
    <ImageTool title={t.convert.title} action={t.convert.run} actionMany={t.convert.runMany} formats={['JPEG', 'HEIC', 'PNG', 'WebP', 'AVIF', 'GIF', 'PSD', 'SVG', t.convert.moreFormats]} queue={queue}>
      <h2 className="mb-2.5 font-semibold">{t.convert.to}</h2>
      <ChoiceGroup
        name="format"
        label={t.common.format}
        choices={OUTPUT_FORMATS.map((format) => ({ value: format, label: format.toUpperCase() }))}
        value={options.format}
        onChange={(format) => setOptions({ ...options, format })}
        span={() => 2}
      />
      <p className="mb-4 mt-2.5 min-h-12 text-xs text-muted">{t.convert.hints[options.format]}</p>
      <QualitySlider
        value={isLossless ? 100 : options.quality}
        onChange={(quality) => setOptions({ ...options, quality })}
        disabled={isLossless}
        valueLabel={isLossless ? t.convert.highest : undefined}
      />
      {isAlwaysOpaque(options.format) && (
        <div className="mt-4">
          <h2 className="mb-2.5 font-semibold">{t.convert.background}</h2>
          <ChoiceGroup
            name="background"
            label={t.convert.background}
            choices={[
              { value: 'white', label: t.convert.white },
              { value: 'black', label: t.convert.black },
            ]}
            value={options.background}
            onChange={(background) => setOptions({ ...options, background })}
          />
        </div>
      )}
    </ImageTool>
  )
}
