import ChoiceGroup from '@/components/ChoiceGroup'
import ImageTool from '@/components/ImageTool/ImageTool'
import QualitySlider from '@/components/QualitySlider'
import { OUTPUT_FORMATS, useConvertQueue, type OutputFormat } from '@/tools/convert'

const FORMAT_HINTS: Record<OutputFormat, string> = {
  jpeg: 'Compatibile ovunque, ideale per le foto.',
  png: 'Senza perdita, mantiene la trasparenza.',
  webp: 'Leggero, perfetto per il web.',
  avif: 'Il più leggero, ma più lento da creare.',
  tiff: 'Per la stampa e l’archiviazione.',
}

export default function Convert() {
  const queue = useConvertQueue()
  const { options, setOptions } = queue
  const isLossless = options.format === 'png'

  return (
    <ImageTool title="Converti immagini" action="Converti" formats="JPEG, PNG, WebP, AVIF, TIFF o SVG" queue={queue}>
      <h2 className="mb-2.5 font-semibold">Converti in</h2>
      <ChoiceGroup
        name="format"
        label="Formato"
        choices={OUTPUT_FORMATS.map((format) => ({ value: format, label: format.toUpperCase() }))}
        value={options.format}
        onChange={(format) => setOptions({ ...options, format })}
        span={(index) => (index < 3 ? 2 : 3)}
      />
      <p className="mb-4 mt-2.5 min-h-8 text-xs text-muted">{FORMAT_HINTS[options.format]}</p>
      <QualitySlider
        value={isLossless ? 100 : options.quality}
        onChange={(quality) => setOptions({ ...options, quality })}
        disabled={isLossless}
        valueLabel={isLossless ? 'Massima' : undefined}
      />
    </ImageTool>
  )
}
