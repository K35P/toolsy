import type { Messages } from '@/i18n/en'
import type { Crop } from '@/utils/crop'

export interface AppSettings {
  /** "system" or a language of the interface. */
  language: string
  outputPath: string
  /** "system", "light" or "dark". */
  theme: string
  sidePanelCollapsed: boolean
  /** Look for new versions automatically. */
  checkUpdates: boolean
}

export interface ConvertedFileInfo {
  name: string
  path: string
  size: number
  modified: Date
  isDirectory: boolean
}

export interface ConversionResult {
  path: string
  inputSize: number
  outputSize: number
}

export type ResizeTarget =
  | { mode: 'percent'; percent: number }
  | { mode: 'contain'; width: number | null; height: number | null; enlarge: boolean }
  | { mode: 'cover'; width: number; height: number }

export type WatermarkSource = { kind: 'text'; text: string; dark: boolean } | { kind: 'logo'; path: string }

export type HideStyle = 'solid' | 'pixels' | 'blur'

export interface ImageEdits {
  rotation: number
  mirrored: boolean
  hidden: (Crop & { style: HideStyle })[]
  crop: Crop
  /** Size, opacity and position go from 0 to 1. */
  watermark: { source: WatermarkSource; size: number; opacity: number; x: number; y: number } | null
}

export type MetadataRemoval = 'all' | 'location'

export interface ImageMetadata {
  /** Latitude and longitude, north and east are positive. */
  location: [number, number] | null
  fields: { name: keyof Messages['metadata']['fields']; value: string }[]
  otherTags: number
  /** Kinds of metadata besides EXIF. */
  blocks: (keyof Messages['metadata']['blocks'])[]
}

export interface PdfOutput {
  /** The new file, or the folder that holds the new files. */
  path: string
  count: number
}

export interface FolderPickerResult {
  canceled: boolean
  filePaths: string[]
}
