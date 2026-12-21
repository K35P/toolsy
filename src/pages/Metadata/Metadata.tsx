import ChoiceGroup from '@/components/ChoiceGroup'
import ImageTool from '@/components/ImageTool/ImageTool'
import { useMetadataQueue } from '@/tools/metadata'
import MetadataSummary from './MetadataSummary'

export default function Metadata() {
  const queue = useMetadataQueue()
  const { removal } = queue.options

  return (
    <ImageTool
      title="Metadati delle foto"
      action="Rimuovi"
      actionMany={(count) => `Pulisci ${count} immagini`}
      formats="JPEG, HEIC, PNG, WebP, AVIF o TIFF"
      queue={queue}
      renderDetails={(item) => <MetadataSummary path={item.result?.path ?? item.path} />}
    >
      <h2 className="mb-2.5 font-semibold">Cosa rimuovere</h2>
      <ChoiceGroup
        name="metadata-removal"
        label="Cosa rimuovere"
        choices={[
          { value: 'all', label: 'Tutto' },
          { value: 'location', label: 'Posizione' },
        ]}
        value={removal}
        onChange={(value) => queue.setOptions({ removal: value })}
      />
      <p className="mt-3 min-h-24 text-xs text-muted">
        {removal === 'all'
          ? 'Via posizione, data, fotocamera, autore e programmi usati. Restano rotazione e colori.'
          : 'Via le coordinate e i blocchi che possono nominare luoghi (XMP e IPTC). Restano data, fotocamera e autore.'}{' '}
        L’immagine non viene ricompressa.
      </p>
    </ImageTool>
  )
}
