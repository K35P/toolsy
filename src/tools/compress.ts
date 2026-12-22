import { desktopApi } from '@/api/desktop'
import { isPdf, RASTER_EXTENSIONS } from '@/utils/fileManager'
import { createImageQueue } from './createImageQueue'

export interface CompressOptions {
  mode: 'quality' | 'size'
  quality: number
  maxKilobytes: number
}

export const { Provider: CompressProvider, useQueue: useCompressQueue } = createImageQueue<CompressOptions>({
  storageKey: 'toolsy-compression-options',
  extensions: [...RASTER_EXTENSIONS, 'pdf'],
  defaults: { mode: 'quality', quality: 70, maxKilobytes: 500 },
  prepare: async (path, password) => {
    if (isPdf(path)) await desktopApi.getPdfPageCount(path, password)
  },
  isValid: ({ mode, quality, maxKilobytes }) =>
    mode === 'size'
      ? Number.isInteger(maxKilobytes) && maxKilobytes >= 1 && maxKilobytes <= 1_000_000
      : mode === 'quality' && quality >= 1 && quality <= 100,
  isSameOutput: (a, b) =>
    a.mode === b.mode && (a.mode === 'size' ? a.maxKilobytes === b.maxKilobytes : a.quality === b.quality),
  process: (path, { mode, quality, maxKilobytes }) =>
    desktopApi.compressFile(path, quality, mode === 'size' ? maxKilobytes * 1024 : null),
})
