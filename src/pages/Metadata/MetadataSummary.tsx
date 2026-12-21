import { ChevronDownIcon, MapPinIcon, ShieldCheckIcon } from '@heroicons/react/24/outline'
import { useEffect, useState } from 'react'
import { desktopApi } from '@/api/desktop'
import type { ImageMetadata } from '@/types/desktop-api'
import { errorMessage } from '@/utils/fileManager'

const coordinate = (value: number, positive: string, negative: string) =>
  `${Math.abs(value).toLocaleString('it-IT', { maximumFractionDigits: 5 })}° ${value < 0 ? negative : positive}`

/** What a file says about who took it, where and when. */
export default function MetadataSummary({ path }: { path: string }) {
  const [state, setState] = useState<{ metadata?: ImageMetadata; error?: string }>({})

  useEffect(() => {
    let active = true
    setState({})
    desktopApi.getMetadata(path).then(
      (metadata) => active && setState({ metadata }),
      (error) => active && setState({ error: errorMessage(error, 'Metadati non leggibili') }),
    )
    return () => {
      active = false
    }
  }, [path])

  const { metadata, error } = state
  if (error) return <p className="mt-2 text-xs text-red-700">{error}</p>
  if (!metadata) return <p className="mt-2 text-xs text-muted">Lettura…</p>

  const { location, fields, otherTags, blocks } = metadata
  const rows = [
    ...(location
      ? [{ label: 'Posizione', value: `${coordinate(location[0], 'N', 'S')}, ${coordinate(location[1], 'E', 'O')}` }]
      : []),
    ...fields,
    ...(otherTags > 0 ? [{ label: 'Altri dati tecnici', value: String(otherTags) }] : []),
    ...(blocks.length > 0 ? [{ label: 'Altri contenuti', value: blocks.join(', ') }] : []),
  ]

  if (rows.length === 0) {
    return (
      <p className="mt-2 flex items-center gap-1.5 text-xs text-mint-700">
        <ShieldCheckIcon className="size-4" /> Nessun metadato
      </p>
    )
  }

  return (
    <details className="group mt-2 text-xs">
      <summary className="flex cursor-pointer list-none items-center gap-2 rounded [&::-webkit-details-marker]:hidden">
        {location && (
          <span className="flex shrink-0 items-center gap-1 rounded-full bg-[#ffefd6] px-2 py-0.5 font-semibold text-[#8a5200]">
            <MapPinIcon className="size-3.5" /> Posizione
          </span>
        )}
        <span className="min-w-0 truncate text-muted">
          {fields.length > 0 ? fields.slice(0, 2).map((field) => field.value).join(' · ') : 'Altri dati'}
        </span>
        <ChevronDownIcon aria-hidden="true" className="size-3.5 shrink-0 text-muted transition-transform group-open:rotate-180" />
      </summary>
      <dl className="mt-2 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 rounded-xl bg-black/[.03] p-3">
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
