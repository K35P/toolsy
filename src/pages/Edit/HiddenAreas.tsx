import { useEffect, useRef, type PointerEvent } from 'react'
import { useMessages } from '@/i18n'
import type { EditItem, HiddenArea } from '@/tools/edit'
import { areaBetween, type Crop, type Size } from '@/utils/crop'
import Frame, { frameStyle } from './Frame'

/** Same values used when saving. */
const CELLS = 3
const MIN_CELL = 16
const MIN_CELL_FRACTION = 40

/** Small enough for a line of text in a large photo. */
export const MIN_AREA_SIDE = 0.005
/** In pixels: a shorter drag is a click. */
const DRAW_THRESHOLD = 4

interface CoverProps {
  area: HiddenArea
  item: EditItem
  picture: HTMLImageElement
  /** Size of the image after the rotation. */
  image: Size
}

/** What replaces an area: one point of the canvas for each cell, enlarged by the browser. */
export function Cover({ area, item: { rotation, mirrored }, picture, image }: CoverProps) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const { x, y, width, height, style } = area
  const areaWidth = width * image.width
  const areaHeight = height * image.height
  const cell = Math.max(
    Math.ceil(Math.min(areaWidth, areaHeight) / CELLS),
    Math.floor(Math.min(image.width, image.height) / MIN_CELL_FRACTION),
    MIN_CELL,
  )
  const columns = Math.ceil(areaWidth / cell)
  const rows = Math.ceil(areaHeight / cell)

  useEffect(() => {
    const context = canvas.current?.getContext('2d')
    if (!context) return
    context.resetTransform()
    context.clearRect(0, 0, columns, rows)
    context.imageSmoothingQuality = 'high'
    context.scale(columns / width, rows / height)
    context.translate(-x, -y)
    // From here on the image goes from 0 to 1, as the areas do.
    context.translate(0.5, 0.5)
    context.scale(mirrored ? -1 : 1, 1)
    context.rotate((rotation * Math.PI) / 180)
    context.drawImage(picture, -0.5, -0.5, 1, 1)
  }, [x, y, width, height, columns, rows, rotation, mirrored, picture, style])

  if (style === 'solid') return <div className="absolute bg-black" style={frameStyle(area)} />
  return (
    <div className="absolute overflow-hidden bg-[repeating-conic-gradient(#dfe1e8_0_25%,#fff_0_50%)] bg-[length:16px_16px]" style={frameStyle(area)}>
      <canvas ref={canvas} width={columns} height={rows} className="size-full" style={{ imageRendering: style === 'pixels' ? 'pixelated' : 'auto' }} />
    </div>
  )
}

interface HiddenAreasProps {
  areas: HiddenArea[]
  selectedId: number | null
  onSelect: (id: number | null) => void
  onAdd: (area: Crop) => number
  onChange: (id: number, area: Crop) => void
  onRemove: (id: number) => void
  shown: Size
  image: Size
  isLocked: boolean
}

/** Draws new areas on the image, and changes the ones already there. */
export default function HiddenAreas({
  areas,
  selectedId,
  onSelect,
  onAdd,
  onChange,
  onRemove,
  shown,
  image,
  isLocked,
}: HiddenAreasProps) {
  const t = useMessages()
  const drawing = useRef<{ x: number; y: number; id: number | null } | null>(null)

  const position = (event: PointerEvent) => {
    const bounds = event.currentTarget.getBoundingClientRect()
    return { x: (event.clientX - bounds.left) / bounds.width, y: (event.clientY - bounds.top) / bounds.height }
  }

  const startDrawing = (event: PointerEvent) => {
    if (isLocked || event.button !== 0) return
    event.currentTarget.setPointerCapture(event.pointerId)
    onSelect(null)
    drawing.current = { ...position(event), id: null }
  }

  const draw = (event: PointerEvent) => {
    const start = drawing.current
    if (!start) return
    const end = position(event)
    if (start.id === null) {
      const distance = Math.hypot((end.x - start.x) * shown.width, (end.y - start.y) * shown.height)
      if (distance < DRAW_THRESHOLD) return
      start.id = onAdd(areaBetween(start, end, MIN_AREA_SIDE))
      onSelect(start.id)
    } else {
      onChange(start.id, areaBetween(start, end, MIN_AREA_SIDE))
    }
  }

  const stopDrawing = () => {
    drawing.current = null
  }

  return (
    <div
      onPointerDown={startDrawing}
      onPointerMove={draw}
      onPointerUp={stopDrawing}
      onPointerCancel={stopDrawing}
      className="absolute inset-0 cursor-crosshair touch-none"
    >
      {areas.map((area, index) => (
        <Frame
          key={area.id}
          label={t.edit.hiddenArea(index + 1)}
          value={area}
          onChange={(value) => onChange(area.id, value)}
          shown={shown}
          image={image}
          minSide={MIN_AREA_SIDE}
          isLocked={isLocked}
          handles={area.id === selectedId ? 'outside' : 'none'}
          isSelected={area.id === selectedId}
          onSelect={() => onSelect(area.id)}
          onRemove={() => onRemove(area.id)}
          className={`outline outline-2 ${area.id === selectedId ? 'z-10 outline-mint-500' : 'outline-white/70'}`}
        />
      ))}
    </div>
  )
}
