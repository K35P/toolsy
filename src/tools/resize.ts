import { desktopApi } from '@/api/desktop'
import type { ResizeTarget } from '@/types/desktop-api'
import { RASTER_EXTENSIONS } from '@/utils/fileManager'
import { createImageQueue } from './createImageQueue'

export interface ResizeOptions {
  mode: 'size' | 'percent'
  percent: number
  /** 0 means that the side follows the proportions. */
  width: number
  height: number
  /** With both sides set: cut the excess to get exactly that size. */
  crop: boolean
  enlarge: boolean
}

const MAX_SIDE = 20_000
const MAX_PIXELS = 100_000_000

export function resizeTarget({ mode, percent, width, height, crop, enlarge }: ResizeOptions): ResizeTarget {
  if (mode === 'percent') return { mode: 'percent', percent }
  if (crop && width > 0 && height > 0) return { mode: 'cover', width, height }
  return { mode: 'contain', width: width || null, height: height || null, enlarge }
}

export const { Provider: ResizeProvider, useQueue: useResizeQueue } = createImageQueue<ResizeOptions>({
  storageKey: 'toolsy-resize-options',
  extensions: RASTER_EXTENSIONS,
  defaults: { mode: 'size', percent: 50, width: 1920, height: 0, crop: false, enlarge: false },
  isValid: ({ mode, percent, width, height }) =>
    mode === 'percent'
      ? percent >= 1 && percent <= 400
      : mode === 'size' &&
        width + height > 0 &&
        width <= MAX_SIDE &&
        height <= MAX_SIDE &&
        width * height <= MAX_PIXELS,
  isSameOutput: (a, b) => JSON.stringify(resizeTarget(a)) === JSON.stringify(resizeTarget(b)),
  process: (path, options) => desktopApi.resizeImage(path, resizeTarget(options)),
})
