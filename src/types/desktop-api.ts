export interface AppSettings {
  language: string
  outputPath: string
  theme: string
  sidePanelCollapsed: boolean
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

export interface PdfOutput {
  /** The new file, or the folder that holds the new files. */
  path: string
  count: number
}

export interface FolderPickerResult {
  canceled: boolean
  filePaths: string[]
}
