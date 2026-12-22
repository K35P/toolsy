import { getVersion } from '@tauri-apps/api/app'
import { Channel, invoke, isTauri } from '@tauri-apps/api/core'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { confirm, open } from '@tauri-apps/plugin-dialog'
import { openUrl } from '@tauri-apps/plugin-opener'
import { messages } from '../i18n'
import type { PdfOptions, PdfPage } from '../tools/pdf'
import type {
  AppSettings,
  ConversionResult,
  ConvertedFileInfo,
  FolderPickerResult,
  ImageEdits,
  ImageMetadata,
  MetadataRemoval,
  PdfOutput,
  ResizeTarget,
  WatermarkSource,
} from '../types/desktop-api'

const tauriRuntime = isTauri()

const platform = (() => {
  const agent = navigator.userAgent.toLowerCase()
  if (agent.includes('windows')) return 'win32'
  if (agent.includes('macintosh') || agent.includes('mac os')) return 'darwin'
  return 'linux'
})()

function ensureDesktopRuntime() {
  if (!tauriRuntime) {
    throw new Error('Desktop API is only available inside the Toolsy Tauri app')
  }
}

export const desktopApi = {
  isAvailable: tauriRuntime,
  isTauri: tauriRuntime,
  platform,

  async minimize() {
    ensureDesktopRuntime()
    return getCurrentWindow().minimize()
  },

  async maximize() {
    ensureDesktopRuntime()
    return getCurrentWindow().toggleMaximize()
  },

  async close() {
    ensureDesktopRuntime()
    return getCurrentWindow().close()
  },

  async selectFiles(name: string, extensions: string[], multiple = true): Promise<string[]> {
    ensureDesktopRuntime()
    const selected = await open({
      multiple,
      filters: [{
        name,
        extensions,
      }],
    })
    return typeof selected === 'string' ? [selected] : (selected ?? [])
  },

  async onFileDrop({ onHover, onDrop }: {
    onHover: (isHovering: boolean) => void
    onDrop: (paths: string[]) => void
  }) {
    ensureDesktopRuntime()
    return getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (payload.type === 'enter') onHover(true)
      if (payload.type === 'leave' || payload.type === 'drop') onHover(false)
      if (payload.type === 'drop') onDrop(payload.paths)
    })
  },

  async selectOutputFolder(): Promise<FolderPickerResult> {
    ensureDesktopRuntime()
    const selected = await open({
      directory: true,
      multiple: false,
      title: messages().settings.chooseFolder,
    })
    return {
      canceled: !selected,
      filePaths: typeof selected === 'string' ? [selected] : [],
    }
  },

  async ensureConversionsDir(): Promise<string> {
    ensureDesktopRuntime()
    return invoke('ensure_conversions_dir')
  },

  async convertImage(filePath: string, format: string, quality: number, background: string): Promise<ConversionResult> {
    ensureDesktopRuntime()
    return invoke('convert_image', { inputPath: filePath, format, quality, background })
  },

  /** Images and PDF files. Without `maxBytes` the given quality is used, otherwise the best one that fits. */
  async compressFile(filePath: string, quality: number, maxBytes: number | null): Promise<ConversionResult> {
    ensureDesktopRuntime()
    return invoke('compress_file', { inputPath: filePath, quality, maxBytes })
  },

  async resizeImage(filePath: string, target: ResizeTarget): Promise<ConversionResult> {
    ensureDesktopRuntime()
    return invoke('resize_image', { inputPath: filePath, target })
  },

  async editImage(filePath: string, edits: ImageEdits): Promise<ConversionResult> {
    ensureDesktopRuntime()
    return invoke('edit_image', { inputPath: filePath, edits })
  },

  /** Preview for the editor, with the size of the original image. */
  async getEditPreview(filePath: string) {
    ensureDesktopRuntime()
    const response = await invoke<ArrayBuffer>('edit_preview', { filePath })
    const header = new DataView(response)
    return {
      size: { width: header.getUint32(0, true), height: header.getUint32(4, true) },
      bytes: response.slice(8),
    }
  },

  /** PNG bytes of the watermark alone. */
  async getWatermarkPreview(source: WatermarkSource): Promise<ArrayBuffer> {
    ensureDesktopRuntime()
    return invoke('watermark_preview', { source })
  },

  async getMetadata(filePath: string): Promise<ImageMetadata> {
    ensureDesktopRuntime()
    return invoke('read_metadata', { filePath })
  },

  /** The image is not compressed again. */
  async removeMetadata(filePath: string, removal: MetadataRemoval): Promise<ConversionResult> {
    ensureDesktopRuntime()
    return invoke('remove_metadata', { inputPath: filePath, removal })
  },

  /** PNG bytes of a small preview. */
  async getThumbnail(filePath: string): Promise<ArrayBuffer> {
    ensureDesktopRuntime()
    return invoke('image_thumbnail', { filePath })
  },

  /** Rejects when the file is damaged, or protected and the password is missing or wrong. */
  async getPdfPageCount(filePath: string, password?: string): Promise<number> {
    ensureDesktopRuntime()
    return invoke('pdf_page_count', { filePath, password })
  },

  /** PNG bytes of a small preview. */
  async getPdfPagePreview(filePath: string, page: number): Promise<ArrayBuffer> {
    ensureDesktopRuntime()
    return invoke('pdf_page_preview', { filePath, page })
  },

  /** `onProgress` receives the number of pages done. */
  async savePdf(
    pages: PdfPage[],
    { kind, format, dpi, name, password }: PdfOptions,
    onProgress: (done: number) => void,
  ): Promise<PdfOutput> {
    ensureDesktopRuntime()
    return invoke('save_pdf', {
      request: {
        pages,
        name: name.trim() || messages().pdf.defaultName,
        output: kind === 'images' ? { kind, format, dpi } : { kind },
        password: kind === 'images' ? null : password || null,
      },
      onProgress: new Channel<number>(onProgress),
    })
  },

  async openPath(filePath: string) {
    ensureDesktopRuntime()
    return invoke<void>('open_path', { filePath })
  },

  async getConvertedFiles(): Promise<ConvertedFileInfo[]> {
    ensureDesktopRuntime()
    const files = await invoke<Array<{
      name: string
      path: string
      size: number
      modified: string
      isDirectory: boolean
    }>>('list_converted_files')
    return files.map((file) => ({ ...file, modified: new Date(Number(file.modified)) }))
  },

  async openConvertedFile(filePath: string) {
    ensureDesktopRuntime()
    return invoke<void>('open_converted_file', { filePath })
  },

  // Use this instead of window.confirm, which is asynchronous (always truthy) inside Tauri.
  async confirmDelete(message: string): Promise<boolean> {
    ensureDesktopRuntime()
    return confirm(message, {
      title: 'Toolsy',
      kind: 'warning',
      okLabel: messages().files.delete,
      cancelLabel: messages().files.cancel,
    })
  },

  async deleteConvertedFile(filePath: string) {
    ensureDesktopRuntime()
    return invoke<boolean>('delete_converted_file', { filePath })
  },

  async openConversionsFolder() {
    ensureDesktopRuntime()
    return invoke<void>('open_conversions_folder')
  },

  async getVersion(): Promise<string> {
    ensureDesktopRuntime()
    return getVersion()
  },

  /** New version, or null when the app is up to date. */
  async checkUpdate(): Promise<string | null> {
    ensureDesktopRuntime()
    return invoke('check_update')
  },

  /** `onProgress` receives numbers from 0 to 1. Returns the version that is ready to install. */
  async downloadUpdate(onProgress: (done: number) => void): Promise<string | null> {
    ensureDesktopRuntime()
    return invoke('download_update', { onProgress: new Channel<number>(onProgress) })
  },

  /** Closes the app and opens the new version. */
  async installUpdate(): Promise<void> {
    ensureDesktopRuntime()
    return invoke('install_update')
  },

  async getSettings(): Promise<AppSettings> {
    ensureDesktopRuntime()
    return invoke<AppSettings>('get_settings')
  },

  async updateSettings(newSettings: Partial<AppSettings>) {
    ensureDesktopRuntime()
    const current = await invoke<AppSettings>('get_settings')
    return invoke<boolean>('update_settings', { newSettings: { ...current, ...newSettings } })
  },

  async getCustomOutputPath() {
    ensureDesktopRuntime()
    return invoke<string>('get_custom_output_path')
  },

  async setCustomOutputPath(customPath: string) {
    ensureDesktopRuntime()
    return invoke<boolean>('set_custom_output_path', { customPath })
  },

  async getSidePanelState() {
    ensureDesktopRuntime()
    return invoke<boolean>('get_side_panel_state')
  },

  async setSidePanelState(collapsed: boolean) {
    ensureDesktopRuntime()
    return invoke<boolean>('set_side_panel_state', { collapsed })
  },

  async openExternal(url: string) {
    ensureDesktopRuntime()
    const parsed = new URL(url)
    if (parsed.href !== 'https://github.com/K35P/toolsy') {
      throw new Error('External URL is not allowed')
    }
    return openUrl(parsed.href)
  },
}
