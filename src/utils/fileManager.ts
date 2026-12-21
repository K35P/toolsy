import type { ConvertedFileInfo } from '@/types/desktop-api'

export const RASTER_EXTENSIONS = ['jpg', 'jpeg', 'png', 'webp', 'avif', 'tiff', 'tif']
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

export const errorMessage = (error: unknown, fallback: string) =>
  typeof error === 'string' ? error : error instanceof Error ? error.message : fallback

export const formatFileSize = (bytes: number): string => {
  if (bytes === 0) return '0 B'
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  const index = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1)
  const value = bytes / 1024 ** index
  return `${value.toLocaleString('it-IT', { maximumFractionDigits: 1 })} ${units[index]}`
}

export const formatRelativeTime = (date: Date): string => {
  const minutes = Math.floor((Date.now() - date.getTime()) / 60_000)
  if (minutes < 1) return 'adesso'
  if (minutes < 60) return `${minutes} min fa`
  const hours = Math.floor(minutes / 60)
  if (hours < 24) return hours === 1 ? '1 ora fa' : `${hours} ore fa`
  const days = Math.floor(hours / 24)
  if (days < 7) return days === 1 ? 'ieri' : `${days} giorni fa`
  return date.toLocaleDateString('it-IT')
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
