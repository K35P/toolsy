import { useEffect, useRef, useState, type KeyboardEvent, type PointerEvent } from 'react'
import { useMessages } from '@/i18n'
import { ratioValue, type EditItem, type Watermark } from '@/tools/edit'
import { moveCrop, resizeCrop, type Crop, type Handle, type Size } from '@/utils/crop'

/** Same value used when saving. */
const WATERMARK_MARGIN = 0.03
const KEYBOARD_STEP = 0.01

const CORNERS: Handle[] = [
  { x: -1, y: -1 },
  { x: 1, y: -1 },
  { x: 1, y: 1 },
  { x: -1, y: 1 },
]
const SIDES: Handle[] = [
  { x: 0, y: -1 },
  { x: 1, y: 0 },
  { x: 0, y: 1 },
  { x: -1, y: 0 },
]

const cursor = ({ x, y }: Handle) => (x === 0 ? 'ns-resize' : y === 0 ? 'ew-resize' : x === y ? 'nwse-resize' : 'nesw-resize')

/** Where the watermark goes inside the crop, in the same unit as `area`. */
function watermarkBox(area: Size, mark: Size, { size, x, y }: Watermark) {
  const margin = Math.min(area.width, area.height) * WATERMARK_MARGIN
  const free = { width: area.width - 2 * margin, height: area.height - 2 * margin }
  const width = Math.min((area.width * size) / 100, free.width, (free.height * mark.width) / mark.height)
  const height = (width * mark.height) / mark.width
  return { width, height, left: margin + (free.width - width) * x, top: margin + (free.height - height) * y }
}

interface StageProps {
  item: EditItem
  url: string
  /** Size of the image after the rotation. */
  image: Size
  watermark: Watermark
  mark: { url: string; size: Size } | null
  isLocked: boolean
  onCrop: (crop: Crop) => void
}

/** Preview of the image, with the area to keep and the watermark on top. */
export default function Stage({ item, url, image, watermark, mark, isLocked, onCrop }: StageProps) {
  const t = useMessages()
  const container = useRef<HTMLDivElement>(null)
  const [space, setSpace] = useState<Size>({ width: 0, height: 0 })
  const drag = useRef<{ handle: Handle | null; x: number; y: number; crop: Crop } | null>(null)
  const { crop, rotation, mirrored } = item
  const ratio = ratioValue(item.ratio)

  useEffect(() => {
    const observer = new ResizeObserver(([entry]) => setSpace(entry.contentRect))
    observer.observe(container.current!)
    return () => observer.disconnect()
  }, [])

  const scale = Math.min(space.width / image.width, space.height / image.height)
  const shown = { width: image.width * scale, height: image.height * scale }
  const isSideways = rotation % 180 !== 0

  const startDrag = (event: PointerEvent, handle: Handle | null) => {
    if (isLocked || event.button !== 0) return
    event.stopPropagation()
    event.currentTarget.setPointerCapture(event.pointerId)
    drag.current = { handle, x: event.clientX, y: event.clientY, crop }
  }

  const handleMove = (event: PointerEvent) => {
    if (!drag.current) return
    const start = drag.current
    const dx = (event.clientX - start.x) / shown.width
    const dy = (event.clientY - start.y) / shown.height
    onCrop(start.handle ? resizeCrop(start.crop, start.handle, dx, dy, ratio, image) : moveCrop(start.crop, dx, dy))
  }

  const stopDrag = () => {
    drag.current = null
  }

  const handleKeyDown = (event: KeyboardEvent) => {
    const directions: Record<string, [number, number]> = {
      ArrowLeft: [-1, 0],
      ArrowRight: [1, 0],
      ArrowUp: [0, -1],
      ArrowDown: [0, 1],
    }
    const direction = directions[event.key]
    if (!direction || isLocked) return
    event.preventDefault()
    const [dx, dy] = direction.map((value) => value * KEYBOARD_STEP)
    onCrop(event.shiftKey ? resizeCrop(crop, { x: 1, y: 1 }, dx, dy, ratio, image) : moveCrop(crop, dx, dy))
  }

  const percent = (value: number) => `${value * 100}%`
  const box = mark && watermarkBox({ width: shown.width * crop.width, height: shown.height * crop.height }, mark.size, watermark)

  return (
    <div ref={container} className="relative min-h-0 flex-1">
      {shown.width > 0 && (
        <div
          className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 overflow-hidden bg-[repeating-conic-gradient(#dfe1e8_0_25%,#fff_0_50%)] bg-[length:16px_16px]"
          style={shown}
        >
          <img
            src={url}
            alt=""
            draggable={false}
            className="absolute left-1/2 top-1/2 max-w-none"
            style={{
              width: isSideways ? shown.height : shown.width,
              height: isSideways ? shown.width : shown.height,
              transform: `translate(-50%, -50%) scaleX(${mirrored ? -1 : 1}) rotate(${rotation}deg)`,
            }}
          />
          <div
            role="group"
            tabIndex={0}
            aria-label={t.edit.area}
            onPointerDown={(event) => startDrag(event, null)}
            onPointerMove={handleMove}
            onPointerUp={stopDrag}
            onPointerCancel={stopDrag}
            onKeyDown={handleKeyDown}
            className="absolute cursor-move touch-none shadow-[0_0_0_9999px_rgba(12,13,16,.6)] outline outline-1 -outline-offset-1 outline-white/90 focus-visible:ring-offset-0"
            style={{ left: percent(crop.x), top: percent(crop.y), width: percent(crop.width), height: percent(crop.height) }}
          >
            {mark && box && (
              <img
                src={mark.url}
                alt=""
                draggable={false}
                className="pointer-events-none absolute max-w-none"
                style={{ ...box, opacity: watermark.opacity / 100 }}
              />
            )}
            {[...CORNERS, ...(ratio === null ? SIDES : [])].map((handle) => (
              <span
                key={`${handle.x} ${handle.y}`}
                onPointerDown={(event) => startDrag(event, handle)}
                className="absolute grid size-6 place-items-center"
                style={{
                  cursor: cursor(handle),
                  // Inside the crop, or the handles at the border of the image would be cut.
                  left: percent((handle.x + 1) / 2),
                  top: percent((handle.y + 1) / 2),
                  transform: `translate(${-50 - handle.x * 30}%, ${-50 - handle.y * 30}%)`,
                }}
              >
                <span
                  className={`rounded-full bg-white shadow ${handle.x === 0 ? 'h-1.5 w-5' : handle.y === 0 ? 'h-5 w-1.5' : 'size-3'}`}
                />
              </span>
            ))}
          </div>
        </div>
      )}
    </div>
  )
}
