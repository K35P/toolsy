import { ChevronDownIcon, MapPinIcon, ShieldCheckIcon } from '@heroicons/react/24/outline'
import { useEffect, useState } from 'react'
import { desktopApi } from '@/api/desktop'
import { language, messages, useMessages } from '@/i18n'
import type { ImageMetadata } from '@/types/desktop-api'
import { errorMessage } from '@/utils/fileManager'

const coordinate = (value: number, positive: string, negative: string) =>
  `${Math.abs(value).toLocaleString(language(), { maximumFractionDigits: 5 })}° ${value < 0 ? negative : positive}`

/** What a file says about who took it, where and when. */
export default function MetadataSummary({ path }: { path: string }) {
  const t = useMessages()
  const [state, setState] = useState<{ metadata?: ImageMetadata; error?: string }>({})

  useEffect(() => {
    let active = true
    setState({})
    desktopApi.getMetadata(path).then(
      (metadata) => active && setState({ metadata }),
      (error) => active && setState({ error: errorMessage(error, messages().errors.metadataUnreadable) }),
    )
    return () => {
      active = false
    }
  }, [path])

  const { metadata, error } = state
  if (error) return <p className="mt-2 text-xs text-danger">{error}</p>
  if (!metadata) return <p className="mt-2 text-xs text-muted">{t.metadata.reading}</p>

  const { location, fields, otherTags, blocks } = metadata
  const { compass } = t.metadata
  const rows = [
    ...(location
      ? [{ label: t.metadata.location, value: `${coordinate(location[0], compass.north, compass.south)}, ${coordinate(location[1], compass.east, compass.west)}` }]
      : []),
    ...fields.map(({ name, value }) => ({ label: t.metadata.fields[name], value })),
    ...(otherTags > 0 ? [{ label: t.metadata.otherTags, value: String(otherTags) }] : []),
    ...(blocks.length > 0 ? [{ label: t.metadata.otherBlocks, value: blocks.map((block) => t.metadata.blocks[block]).join(', ') }] : []),
  ]

  if (rows.length === 0) {
    return (
      <p className="mt-2 flex items-center gap-1.5 text-xs text-mint-700">
        <ShieldCheckIcon className="size-4" /> {t.metadata.none}
      </p>
    )
  }

  return (
    <details className="group mt-2 text-xs">
      <summary className="flex cursor-pointer list-none items-center gap-2 rounded [&::-webkit-details-marker]:hidden">
        {location && (
          <span className="flex shrink-0 items-center gap-1 rounded-full bg-warn-100 px-2 py-0.5 font-semibold text-warn-700">
            <MapPinIcon className="size-3.5" /> {t.metadata.location}
          </span>
        )}
        <span className="min-w-0 truncate text-muted">
          {fields.length > 0 ? fields.slice(0, 2).map((field) => field.value).join(' · ') : t.metadata.other}
        </span>
        <ChevronDownIcon aria-hidden="true" className="size-3.5 shrink-0 text-muted transition-transform group-open:rotate-180" />
      </summary>
      <dl className="mt-2 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 rounded-xl bg-ink/[.03] p-3">
        {rows.map(({ label, value }) => (
          <div key={label} className="contents">
            <dt className="text-muted">{label}</dt>
            <dd className="min-w-0 select-text break-words">{value}</dd>
          </div>
        ))}
      </dl>
    </details>
  )
}
