import ChoiceGroup from '@/components/ChoiceGroup'
import ImageTool from '@/components/ImageTool/ImageTool'
import { useMessages } from '@/i18n'
import { useMetadataQueue } from '@/tools/metadata'
import MetadataSummary from './MetadataSummary'

export default function Metadata() {
  const t = useMessages()
  const queue = useMetadataQueue()
  const { removal } = queue.options

  return (
    <ImageTool
      title={t.metadata.title}
      action={t.metadata.run}
      actionMany={t.metadata.runMany}
      formats={['JPEG', 'HEIC', 'PNG', 'WebP', 'AVIF', 'TIFF']}
      queue={queue}
      renderDetails={(item) => <MetadataSummary path={item.result?.path ?? item.path} />}
    >
      <h2 className="mb-2.5 font-semibold">{t.metadata.what}</h2>
      <ChoiceGroup
        name="metadata-removal"
        label={t.metadata.what}
        choices={[
          { value: 'all', label: t.metadata.all },
          { value: 'location', label: t.metadata.location },
        ]}
        value={removal}
        onChange={(value) => queue.setOptions({ removal: value })}
      />
      <p className="mt-3 min-h-24 text-xs text-muted">
        {removal === 'all' ? t.metadata.allHint : t.metadata.locationHint}
      </p>
    </ImageTool>
  )
}
