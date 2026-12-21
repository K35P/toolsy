import { DocumentIcon, FolderIcon, PhotoIcon } from '@heroicons/react/24/outline'
import { useEffect, useRef, useState } from 'react'
import { desktopApi } from '@/api/desktop'
import { isPdf, isSupportedImage } from '@/utils/fileManager'

// Decoding is expensive, so thumbnails load one at a time and are kept for the session.
const cache = new Map<string, Promise<string>>()
let lastLoad: Promise<unknown> = Promise.resolve()

function loadThumbnail(path: string, version: number, page: number | null) {
  const key = `${path}:${version}:${page}`
  let thumbnail = cache.get(key)
  if (!thumbnail) {
    thumbnail = lastLoad.then(async () => {
      const bytes = await (page === null ? desktopApi.getThumbnail(path) : desktopApi.getPdfPagePreview(path, page))
      return URL.createObjectURL(new Blob([bytes], { type: 'image/png' }))
    })
    lastLoad = thumbnail.catch(() => undefined)
    cache.set(key, thumbnail)
  }
  return thumbnail
}

interface ThumbnailProps {
  path: string
  /** Modification time, so that an overwritten file gets a new thumbnail. */
  version?: number
  isDirectory?: boolean
  /** Zero-based page to show, for PDF files. */
  page?: number
  /** Shows the whole picture instead of filling the box. */
  isWhole?: boolean
  /** Size and shape. */
  className: string
}

export default function Thumbnail({
  path,
  version = 0,
  isDirectory = false,
  page = 0,
  isWhole = false,
  className,
}: ThumbnailProps) {
  const container = useRef<HTMLSpanElement>(null)
  const [url, setUrl] = useState<string>()
  const isImage = !isDirectory && isSupportedImage(path)
  const pdfPage = !isDirectory && isPdf(path) ? page : null
  const hasPreview = isImage || pdfPage !== null

  useEffect(() => {
    setUrl(undefined)
    if (!hasPreview || !container.current) return

    let active = true
    const observer = new IntersectionObserver(([entry]) => {
      if (!entry.isIntersecting) return
      observer.disconnect()
      loadThumbnail(path, version, pdfPage).then(
        (value) => active && setUrl(value),
        () => undefined, // Unreadable image: the icon stays.
      )
    })
    observer.observe(container.current)
    return () => {
      active = false
      observer.disconnect()
    }
  }, [path, version, pdfPage, hasPreview])

  const Icon = isDirectory ? FolderIcon : isImage ? PhotoIcon : DocumentIcon

  return (
    <span
      ref={container}
      className={`grid shrink-0 grid-cols-[minmax(0,1fr)] grid-rows-[minmax(0,1fr)] place-items-center overflow-hidden text-muted ${isWhole ? '' : 'bg-[#e6e8ee]'} ${className}`}
    >
      {url ? (
        <img
          src={url}
          alt=""
          draggable={false}
          className={`size-full animate-[fade_.25s_ease-out] ${
            isWhole ? 'object-contain' : pdfPage !== null ? 'object-cover object-top' : 'object-cover'
          }`}
        />
      ) : (
        <Icon className="size-5" />
      )}
    </span>
  )
}
