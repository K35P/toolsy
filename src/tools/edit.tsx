import { createContext, useContext, useRef, useState, type ReactNode } from 'react'
import { desktopApi } from '@/api/desktop'
import { messages } from '@/i18n'
import type { ConversionResult, HideStyle, ImageEdits, WatermarkSource } from '@/types/desktop-api'
import { centeredCrop, FULL_CROP, isFullCrop, mirrorCrop, rotateCrop, type Crop, type Size } from '@/utils/crop'
import { errorMessage, fileExtension, RASTER_EXTENSIONS } from '@/utils/fileManager'

export const RATIOS = ['1:1', '4:3', '16:9', '3:4', '9:16'] as const
export type Ratio = 'free' | (typeof RATIOS)[number]

export const ratioValue = (ratio: Ratio) => {
  if (ratio === 'free') return null
  const [width, height] = ratio.split(':').map(Number)
  return width / height
}

export interface HiddenArea extends Crop {
  id: number
  style: HideStyle
}

/** Applied in this order: rotation, mirroring, hidden areas, crop. */
export interface Transform {
  /** Clockwise, in degrees. */
  rotation: number
  mirrored: boolean
  hidden: HiddenArea[]
  crop: Crop
  ratio: Ratio
}

export interface Watermark {
  kind: 'none' | 'text' | 'logo'
  text: string
  dark: boolean
  logoPath: string
  /** Percentage of the image width. */
  size: number
  /** Percentage. */
  opacity: number
  /** 0 is left or top, 0.5 is the center, 1 is right or bottom. */
  x: number
  y: number
}

export interface EditItem extends Transform {
  id: number
  path: string
  isSaving: boolean
  /** What was applied to the last saved file, to tell whether something changed since. */
  savedEdits?: string
  result?: ConversionResult
  error?: string
}

const NO_CHANGES: Transform = { rotation: 0, mirrored: false, hidden: [], crop: FULL_CROP, ratio: 'free' }

const DEFAULT_WATERMARK: Watermark = {
  kind: 'none',
  text: '',
  dark: false,
  logoPath: '',
  size: 30,
  opacity: 60,
  x: 1,
  y: 1,
}

/** What to draw, or null when there is no watermark or it is not complete yet. */
export const watermarkSource = ({ kind, text, dark, logoPath }: Watermark): WatermarkSource | null => {
  if (kind === 'text' && text.trim()) return { kind, text: text.trim(), dark }
  if (kind === 'logo' && logoPath) return { kind, path: logoPath }
  return null
}

export const isUnchanged = ({ rotation, mirrored, hidden, crop }: Transform) =>
  rotation === 0 && !mirrored && hidden.length === 0 && isFullCrop(crop)

function requestedEdits(transform: Transform, watermark: Watermark): ImageEdits | null {
  const { rotation, mirrored, hidden, crop } = transform
  const source = watermarkSource(watermark)
  if (!source && isUnchanged(transform)) return null
  return {
    rotation,
    mirrored,
    hidden: hidden.map(({ x, y, width, height, style }) => ({ x, y, width, height, style })),
    crop,
    watermark: source && { source, size: watermark.size / 100, opacity: watermark.opacity / 100, x: watermark.x, y: watermark.y },
  }
}

interface EditContextValue {
  items: EditItem[]
  selected: EditItem | undefined
  select: (id: number) => void
  /** Shared by all the images. */
  watermark: Watermark
  setWatermark: (watermark: Watermark) => void
  /** Images with changes that are not saved yet. */
  pending: EditItem[]
  progress: { current: number; total: number } | null
  notice: string
  setNotice: (notice: string) => void
  addFiles: (paths: string[]) => void
  removeItem: (id: number) => void
  clear: () => void
  setCrop: (crop: Crop) => void
  /** Returns the id of the new area. */
  hideArea: (area: Crop, style: HideStyle) => number
  changeArea: (id: number, changes: Partial<Omit<HiddenArea, 'id'>>) => void
  showArea: (id: number) => void
  /** `image` is the size after the rotation. */
  setRatio: (ratio: Ratio, image: Size) => void
  rotate: () => void
  mirror: (axis: 'horizontal' | 'vertical') => void
  reset: () => void
  save: () => Promise<void>
}

const EditContext = createContext<EditContextValue | null>(null)

/** A quarter turn clockwise of the image as it is shown. */
const rotated = ({ rotation, mirrored, hidden, crop, ratio }: Transform): Transform => ({
  // Mirroring comes later and inverts the direction.
  rotation: (rotation + (mirrored ? 270 : 90)) % 360,
  mirrored,
  hidden: hidden.map(rotateCrop),
  crop: rotateCrop(crop),
  ratio: ratio === 'free' ? ratio : (ratio.split(':').reverse().join(':') as Ratio),
})

const mirroredSideways = (transform: Transform): Transform => ({
  ...transform,
  mirrored: !transform.mirrored,
  hidden: transform.hidden.map(mirrorCrop),
  crop: mirrorCrop(transform.crop),
})

export function EditProvider({ children }: { children: ReactNode }) {
  const [items, setItems] = useState<EditItem[]>([])
  const [selectedId, setSelectedId] = useState<number | null>(null)
  const [watermark, setWatermark] = useState(DEFAULT_WATERMARK)
  const [progress, setProgress] = useState<EditContextValue['progress']>(null)
  const [notice, setNotice] = useState('')
  const nextId = useRef(1)

  const selected = items.find((item) => item.id === selectedId) ?? items[0]

  const pending = items.filter((item) => {
    const edits = requestedEdits(item, watermark)
    return edits && JSON.stringify(edits) !== item.savedEdits
  })

  const patch = (id: number, changes: Partial<EditItem>) =>
    setItems((current) => current.map((item) => (item.id === id ? { ...item, ...changes } : item)))

  const transform = (change: (transform: Transform) => Transform) =>
    selected && setItems((current) => current.map((item) => (item.id === selected.id ? { ...item, ...change(item) } : item)))

  const addFiles = (paths: string[]) => {
    const supported = paths.filter((path) => RASTER_EXTENSIONS.includes(fileExtension(path)))
    const added = [...new Set(supported)].map((path): EditItem => ({ ...NO_CHANGES, id: nextId.current++, path, isSaving: false }))
    setItems((current) => {
      const present = new Set(current.map((item) => item.path))
      return [...current, ...added.filter((item) => !present.has(item.path))]
    })
    const rejected = paths.length - supported.length
    setNotice(rejected === 0 ? '' : messages().common.ignored(rejected))
  }

  const save = async () => {
    if (progress || pending.length === 0) return
    setNotice('')
    for (const [index, item] of pending.entries()) {
      const edits = requestedEdits(item, watermark)
      if (!edits) continue
      setProgress({ current: index + 1, total: pending.length })
      patch(item.id, { isSaving: true, error: undefined })
      try {
        const result = await desktopApi.editImage(item.path, edits)
        patch(item.id, { isSaving: false, result, savedEdits: JSON.stringify(edits) })
      } catch (error) {
        patch(item.id, { isSaving: false, error: errorMessage(error, messages().failures.generic) })
      }
    }
    setProgress(null)
  }

  return (
    <EditContext.Provider
      value={{
        items,
        selected,
        select: setSelectedId,
        watermark,
        setWatermark,
        pending,
        progress,
        notice,
        setNotice,
        addFiles,
        removeItem: (id) => setItems((current) => current.filter((item) => item.id !== id)),
        clear: () => {
          setItems([])
          setNotice('')
        },
        setCrop: (crop) => transform((current) => ({ ...current, crop })),
        hideArea: ({ x, y, width, height }, style) => {
          const id = nextId.current++
          transform((current) => ({ ...current, hidden: [...current.hidden, { id, x, y, width, height, style }] }))
          return id
        },
        changeArea: (id, changes) =>
          transform((current) => ({
            ...current,
            hidden: current.hidden.map((area) => (area.id === id ? { ...area, ...changes } : area)),
          })),
        showArea: (id) =>
          transform((current) => ({ ...current, hidden: current.hidden.filter((area) => area.id !== id) })),
        setRatio: (ratio, image) =>
          transform((current) => {
            const value = ratioValue(ratio)
            return { ...current, ratio, crop: value === null ? current.crop : centeredCrop(value, image) }
          }),
        rotate: () => transform(rotated),
        mirror: (axis) =>
          transform((current) =>
            // Upside down is half a turn followed by a sideways mirroring.
            mirroredSideways(axis === 'horizontal' ? current : rotated(rotated(current))),
          ),
        reset: () => transform(() => NO_CHANGES),
        save,
      }}
    >
      {children}
    </EditContext.Provider>
  )
}

export function useEdit() {
  const context = useContext(EditContext)
  if (!context) throw new Error('useEdit must be used inside EditProvider')
  return context
}
