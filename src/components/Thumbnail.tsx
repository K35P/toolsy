import { DocumentIcon, FolderIcon, PhotoIcon } from '@heroicons/react/24/outline'
import { useEffect, useRef, useState } from 'react'
import { desktopApi } from '@/api/desktop'
import { isSupportedImage } from '@/utils/fileManager'

// Decoding is expensive, so thumbnails load one at a time and are kept for the session.
const cache = new Map<string, Promise<string>>()
let lastLoad: Promise<unknown> = Promise.resolve()

function loadThumbnail(path: string, version: number) {
  const key = `${path}:${version}`
  let thumbnail = cache.get(key)
  if (!thumbnail) {
    thumbnail = lastLoad.then(async () => {
      const bytes = await desktopApi.getThumbnail(path)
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
  /** Size and shape. */
  className: string
}

export default function Thumbnail({ path, version = 0, isDirectory = false, className }: ThumbnailProps) {
  const container = useRef<HTMLSpanElement>(null)
  const [url, setUrl] = useState<string>()
  const isImage = !isDirectory && isSupportedImage(path)

  useEffect(() => {
    setUrl(undefined)
    if (!isImage || !container.current) return

    let active = true
    const observer = new IntersectionObserver(([entry]) => {
      if (!entry.isIntersecting) return
      observer.disconnect()
      loadThumbnail(path, version).then(
        (value) => active && setUrl(value),
        () => undefined, // Unreadable image: the icon stays.
      )
    })
    observer.observe(container.current)
    return () => {
      active = false
      observer.disconnect()
    }
  }, [path, version, isImage])

  const Icon = isDirectory ? FolderIcon : isImage ? PhotoIcon : DocumentIcon

  return (
    <span ref={container} className={`grid shrink-0 place-items-center overflow-hidden bg-[#e6e8ee] text-muted ${className}`}>
      {url ? (
        <img src={url} alt="" draggable={false} className="size-full animate-[fade_.25s_ease-out] object-cover" />
      ) : (
        <Icon className="size-5" />
      )}
    </span>
  )
}
