import { language, messages } from '@/i18n'
import type { ConvertedFileInfo } from '@/types/desktop-api'

export const RASTER_EXTENSIONS = ['jpg', 'jpeg', 'png', 'webp', 'avif', 'tiff', 'tif', 'heic', 'heif', 'hif']
export const IMAGE_EXTENSIONS = [...RASTER_EXTENSIONS, 'svg']

export const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path

export const fileExtension = (path: string) => {
  const name = fileName(path)
  const dot = name.lastIndexOf('.')
  return dot > 0 ? name.slice(dot + 1).toLowerCase() : ''
}

export const fileStem = (path: string) => {
  const name = fileName(path)
  const dot = name.lastIndexOf('.')
  return dot > 0 ? name.slice(0, dot) : name
}

export const isPdf = (path: string) => fileExtension(path) === 'pdf'

export const isSupportedImage = (path: string) => IMAGE_EXTENSIONS.includes(fileExtension(path))

/** Text for an error, which can be a code from the Rust side, with or without details after a colon. */
export const errorMessage = (error: unknown, fallback: string) => {
  const text = error instanceof Error ? error.message : String(error)
  const [code] = text.split(':', 1)
  const { errors } = messages()
  return Object.hasOwn(errors, code)
    ? errors[code as keyof typeof errors] + text.slice(code.length)
    : `${fallback}: ${text}`
}

/** For example "JPEG, PNG or WebP". */
export const formatList = (items: string[]) => new Intl.ListFormat(language(), { type: 'disjunction' }).format(items)

export const formatFileSize = (bytes: number): string => {
  if (bytes === 0) return '0 B'
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  const index = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1)
  const value = bytes / 1024 ** index
  return `${value.toLocaleString(language(), { maximumFractionDigits: 1 })} ${units[index]}`
}

export const formatRelativeTime = (date: Date): string => {
  const relative = new Intl.RelativeTimeFormat(language(), { numeric: 'auto', style: 'short' })
  const minutes = Math.floor((Date.now() - date.getTime()) / 60_000)
  if (minutes < 1) return relative.format(0, 'second')
  if (minutes < 60) return relative.format(-minutes, 'minute')
  const hours = Math.floor(minutes / 60)
  if (hours < 24) return relative.format(-hours, 'hour')
  const days = Math.floor(hours / 24)
  return days < 7 ? relative.format(-days, 'day') : date.toLocaleDateString(language())
}

export type SortKey = 'name' | 'size' | 'modified'

/** Names from A to Z, sizes and dates from the largest. */
export const sortFiles = (files: ConvertedFileInfo[], sortBy: SortKey) => {
  const compare = {
    name: (a: ConvertedFileInfo, b: ConvertedFileInfo) => a.name.localeCompare(b.name),
    size: (a: ConvertedFileInfo, b: ConvertedFileInfo) => b.size - a.size,
    modified: (a: ConvertedFileInfo, b: ConvertedFileInfo) => b.modified.getTime() - a.modified.getTime(),
  }[sortBy]
  return [...files].sort(compare)
}
