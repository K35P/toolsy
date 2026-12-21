import ChoiceGroup from '@/components/ChoiceGroup'
import ImageTool from '@/components/ImageTool/ImageTool'
import QualitySlider from '@/components/QualitySlider'
import { useMessages } from '@/i18n'
import { OUTPUT_FORMATS, useConvertQueue } from '@/tools/convert'

export default function Convert() {
  const t = useMessages()
  const queue = useConvertQueue()
  const { options, setOptions } = queue
  const isLossless = options.format === 'png'

  return (
    <ImageTool title={t.convert.title} action={t.convert.run} actionMany={t.convert.runMany} formats={['JPEG', 'HEIC', 'PNG', 'WebP', 'AVIF', 'TIFF', 'SVG']} queue={queue}>
      <h2 className="mb-2.5 font-semibold">{t.convert.to}</h2>
      <ChoiceGroup
        name="format"
        label={t.common.format}
        choices={OUTPUT_FORMATS.map((format) => ({ value: format, label: format.toUpperCase() }))}
        value={options.format}
        onChange={(format) => setOptions({ ...options, format })}
        span={(index) => (index < 3 ? 2 : 3)}
      />
      <p className="mb-4 mt-2.5 min-h-8 text-xs text-muted">{t.convert.hints[options.format]}</p>
      <QualitySlider
        value={isLossless ? 100 : options.quality}
        onChange={(quality) => setOptions({ ...options, quality })}
        disabled={isLossless}
        valueLabel={isLossless ? t.convert.highest : undefined}
      />
    </ImageTool>
  )
}
