import { useEffect, useRef, useState, type ReactNode } from 'react'
import { useMessages } from '@/i18n'
import { ratioValue, type EditItem, type Watermark } from '@/tools/edit'
import type { Crop, Size } from '@/utils/crop'
import Frame, { frameStyle } from './Frame'
import { Cover } from './HiddenAreas'

/** Same value used when saving. */
const WATERMARK_MARGIN = 0.03

/** Dims everything outside of the crop. */
const SHADE = 'shadow-[0_0_0_9999px_rgba(12,13,16,.6)] outline outline-1 -outline-offset-1 outline-white/90'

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
  picture: HTMLImageElement
  /** Size of the image after the rotation. */
  image: Size
  watermark: Watermark
  mark: { url: string; size: Size } | null
  isLocked: boolean
  onCrop: (crop: Crop) => void
  /** Drawn over the image in place of the crop handles. Receives the size of the image on the screen. */
  renderTool?: (shown: Size) => ReactNode
}

/** Preview of the image, with the hidden areas, the area to keep and the watermark on top. */
export default function Stage({ item, picture, image, watermark, mark, isLocked, onCrop, renderTool }: StageProps) {
  const t = useMessages()
  const container = useRef<HTMLDivElement>(null)
  const [space, setSpace] = useState<Size>({ width: 0, height: 0 })
  const { crop, rotation, mirrored } = item

  useEffect(() => {
    const observer = new ResizeObserver(([entry]) => setSpace(entry.contentRect))
    observer.observe(container.current!)
    return () => observer.disconnect()
  }, [])

  const scale = Math.min(space.width / image.width, space.height / image.height)
  const shown = { width: image.width * scale, height: image.height * scale }
  const isSideways = rotation % 180 !== 0

  const box = mark && watermarkBox({ width: shown.width * crop.width, height: shown.height * crop.height }, mark.size, watermark)
  const markImage = mark && box && (
    <img
      src={mark.url}
      alt=""
      draggable={false}
      className="pointer-events-none absolute max-w-none"
      style={{ ...box, opacity: watermark.opacity / 100 }}
    />
  )

  return (
    <div ref={container} className="relative min-h-0 flex-1">
      {shown.width > 0 && (
        <div className="absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2" style={shown}>
          <div className="absolute inset-0 overflow-hidden bg-[repeating-conic-gradient(#dfe1e8_0_25%,#fff_0_50%)] bg-[length:16px_16px]">
            <img
              src={picture.src}
              alt=""
              draggable={false}
              className="absolute left-1/2 top-1/2 max-w-none"
              style={{
                width: isSideways ? shown.height : shown.width,
                height: isSideways ? shown.width : shown.height,
                transform: `translate(-50%, -50%) scaleX(${mirrored ? -1 : 1}) rotate(${rotation}deg)`,
              }}
            />
            {item.hidden.map((area) => (
              <Cover key={area.id} area={area} item={item} picture={picture} image={image} />
            ))}
            {renderTool ? (
              <div className={`pointer-events-none absolute ${SHADE}`} style={frameStyle(crop)}>
                {markImage}
              </div>
            ) : (
              <Frame
                label={t.edit.area}
                value={crop}
                onChange={onCrop}
                shown={shown}
                image={image}
                ratio={ratioValue(item.ratio)}
                isLocked={isLocked}
                handles="inside"
                className={SHADE}
              >
                {markImage}
              </Frame>
            )}
          </div>
          {renderTool?.(shown)}
        </div>
      )}
    </div>
  )
}
