import { desktopApi } from '@/api/desktop'
import { IMAGE_EXTENSIONS } from '@/utils/fileManager'
import { createImageQueue } from './createImageQueue'

export const OUTPUT_FORMATS = ['jpeg', 'png', 'webp', 'avif', 'tiff'] as const
export type OutputFormat = (typeof OUTPUT_FORMATS)[number]

export interface ConvertOptions {
  format: OutputFormat
  quality: number
}

export const { Provider: ConvertProvider, useQueue: useConvertQueue } = createImageQueue<ConvertOptions>({
  storageKey: 'toolsy-conversion-options',
  extensions: IMAGE_EXTENSIONS,
  defaults: { format: 'webp', quality: 80 },
  isValid: ({ format, quality }) => OUTPUT_FORMATS.includes(format) && quality >= 1 && quality <= 100,
  isSameOutput: (a, b) => a.format === b.format && (a.format === 'png' || a.quality === b.quality),
  process: (path, { format, quality }) => desktopApi.convertImage(path, format, quality),
})
