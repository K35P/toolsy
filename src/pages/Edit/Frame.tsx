import { useEffect, useRef, type KeyboardEvent, type PointerEvent, type ReactNode } from 'react'
import { moveCrop, resizeCrop, type Crop, type Handle, type Size } from '@/utils/crop'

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

export const percent = (value: number) => `${value * 100}%`

export const frameStyle = ({ x, y, width, height }: Crop) => ({
  left: percent(x),
  top: percent(y),
  width: percent(width),
  height: percent(height),
})

interface FrameProps {
  label: string
  value: Crop
  onChange: (value: Crop) => void
  /** Size of the image on the screen. */
  shown: Size
  /** Size of the image after the rotation. */
  image: Size
  /** Width divided by height, or null when it is free. */
  ratio?: number | null
  minSide?: number
  isLocked: boolean
  /** Corners can be dragged from inside the frame, from outside, or not at all. */
  handles: 'inside' | 'outside' | 'none'
  /** Takes the focus when it becomes true, so that the keyboard works at once on new areas. */
  isSelected?: boolean
  onSelect?: () => void
  onRemove?: () => void
  className: string
  children?: ReactNode
}

/** An area of the image that can be moved and resized, with the pointer or the keyboard. */
export default function Frame({
  label,
  value,
  onChange,
  shown,
  image,
  ratio = null,
  minSide,
  isLocked,
  handles,
  isSelected = false,
  onSelect,
  onRemove,
  className,
  children,
}: FrameProps) {
  const frame = useRef<HTMLDivElement>(null)
  const drag = useRef<{ handle: Handle | null; x: number; y: number; value: Crop } | null>(null)

  useEffect(() => {
    if (isSelected) frame.current?.focus({ preventScroll: true })
  }, [isSelected])

  const startDrag = (event: PointerEvent, handle: Handle | null) => {
    if (isLocked || event.button !== 0) return
    event.stopPropagation()
    event.currentTarget.setPointerCapture(event.pointerId)
    onSelect?.()
    drag.current = { handle, x: event.clientX, y: event.clientY, value }
  }

  const handleMove = (event: PointerEvent) => {
    if (!drag.current) return
    const start = drag.current
    const dx = (event.clientX - start.x) / shown.width
    const dy = (event.clientY - start.y) / shown.height
    onChange(
      start.handle
        ? resizeCrop(start.value, start.handle, dx, dy, ratio, image, minSide)
        : moveCrop(start.value, dx, dy),
    )
  }

  const stopDrag = () => {
    drag.current = null
  }

  const handleKeyDown = (event: KeyboardEvent) => {
    if (isLocked) return
    if (onRemove && (event.key === 'Delete' || event.key === 'Backspace')) {
      event.preventDefault()
      return onRemove()
    }
    const directions: Record<string, [number, number]> = {
      ArrowLeft: [-1, 0],
      ArrowRight: [1, 0],
      ArrowUp: [0, -1],
      ArrowDown: [0, 1],
    }
    const direction = directions[event.key]
    if (!direction) return
    event.preventDefault()
    const [dx, dy] = direction.map((side) => side * KEYBOARD_STEP)
    onChange(
      event.shiftKey ? resizeCrop(value, { x: 1, y: 1 }, dx, dy, ratio, image, minSide) : moveCrop(value, dx, dy),
    )
  }

  // Inside, or the handles at the border of the image would be cut. Outside, so that they do not
  // cover small areas.
  const offset = handles === 'inside' ? -30 : 30

  return (
    <div
      ref={frame}
      role="group"
      tabIndex={0}
      aria-label={label}
      onPointerDown={(event) => startDrag(event, null)}
      onPointerMove={handleMove}
      onPointerUp={stopDrag}
      onPointerCancel={stopDrag}
      onKeyDown={handleKeyDown}
      onFocus={onSelect}
      className={`absolute cursor-move touch-none focus-visible:ring-offset-0 ${className}`}
      style={frameStyle(value)}
    >
      {children}
      {handles !== 'none' &&
        [...CORNERS, ...(ratio === null && handles === 'inside' ? SIDES : [])].map((handle) => (
          <span
            key={`${handle.x} ${handle.y}`}
            onPointerDown={(event) => startDrag(event, handle)}
            className={`absolute grid place-items-center ${handles === 'inside' ? 'size-6' : 'size-5'}`}
            style={{
              cursor: cursor(handle),
              left: percent((handle.x + 1) / 2),
              top: percent((handle.y + 1) / 2),
              transform: `translate(${-50 + handle.x * offset}%, ${-50 + handle.y * offset}%)`,
            }}
          >
            <span
              className={`rounded-full bg-white shadow ${handle.x === 0 ? 'h-1.5 w-5' : handle.y === 0 ? 'h-5 w-1.5' : 'size-3'}`}
            />
          </span>
        ))}
    </div>
  )
}
