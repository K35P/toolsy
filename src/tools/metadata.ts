import { desktopApi } from '@/api/desktop'
import type { MetadataRemoval } from '@/types/desktop-api'
import { RASTER_EXTENSIONS } from '@/utils/fileManager'
import { createImageQueue } from './createImageQueue'

export interface MetadataOptions {
  removal: MetadataRemoval
}

export const { Provider: MetadataProvider, useQueue: useMetadataQueue } = createImageQueue<MetadataOptions>({
  storageKey: 'toolsy-metadata-options',
  // Images are not decoded, so iPhone photos work too.
  extensions: [...RASTER_EXTENSIONS, 'heic', 'heif'],
  defaults: { removal: 'all' },
  isValid: ({ removal }) => removal === 'all' || removal === 'location',
  isSameOutput: (a, b) => a.removal === b.removal,
  process: (path, { removal }) => desktopApi.removeMetadata(path, removal),
})
