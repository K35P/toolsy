import { desktopApi } from '@/api/desktop'
import { IMAGE_EXTENSIONS } from '@/utils/fileManager'
import { createImageQueue } from './createImageQueue'

export const OUTPUT_FORMATS = ['jpeg', 'png', 'webp', 'avif', 'gif', 'tiff', 'jxl', 'ico', 'bmp', 'tga', 'qoi', 'ppm'] as const
const BACKGROUNDS = ['white', 'black'] as const
export type OutputFormat = (typeof OUTPUT_FORMATS)[number]

export interface ConvertOptions {
  format: OutputFormat
  quality: number
  /** Color put behind transparent images. */
  background: (typeof BACKGROUNDS)[number]
}

export const hasQuality = (format: OutputFormat) => ['jpeg', 'webp', 'avif', 'tiff'].includes(format)
export const isAlwaysOpaque = (format: OutputFormat) => ['jpeg', 'bmp', 'ppm'].includes(format)

export const { Provider: ConvertProvider, useQueue: useConvertQueue } = createImageQueue<ConvertOptions>({
  storageKey: 'toolsy-conversion-options',
  extensions: IMAGE_EXTENSIONS,
  defaults: { format: 'webp', quality: 80, background: 'white' },
  isValid: ({ format, quality, background }) =>
    OUTPUT_FORMATS.includes(format) && quality >= 1 && quality <= 100 && BACKGROUNDS.includes(background),
  isSameOutput: (a, b) =>
    a.format === b.format &&
    (!hasQuality(a.format) || a.quality === b.quality) &&
    (!isAlwaysOpaque(a.format) || a.background === b.background),
  process: (path, { format, quality, background }) => desktopApi.convertImage(path, format, quality, background),
})
