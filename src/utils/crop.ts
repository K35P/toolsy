/** Relative to the size of the image: from 0 to 1. */
export interface Crop {
  x: number
  y: number
  width: number
  height: number
}

export interface Size {
  width: number
  height: number
}

/** Sides moved by a handle: -1 for left or top, 1 for right or bottom, 0 for none. */
export interface Handle {
  x: -1 | 0 | 1
  y: -1 | 0 | 1
}

export const FULL_CROP: Crop = { x: 0, y: 0, width: 1, height: 1 }

const MIN_SIDE = 0.02

const clamp = (value: number, min: number, max: number) => Math.min(Math.max(value, min), Math.max(min, max))

export const isFullCrop = ({ x, y, width, height }: Crop) => x === 0 && y === 0 && width === 1 && height === 1

/** Largest centered crop with the given proportions (width / height, in pixels). */
export function centeredCrop(ratio: number, image: Size): Crop {
  const relative = (ratio * image.height) / image.width
  const width = Math.min(1, relative)
  const height = Math.min(1, 1 / relative)
  return { x: (1 - width) / 2, y: (1 - height) / 2, width, height }
}

export const moveCrop = (crop: Crop, dx: number, dy: number): Crop => ({
  ...crop,
  x: clamp(crop.x + dx, 0, 1 - crop.width),
  y: clamp(crop.y + dy, 0, 1 - crop.height),
})

/** Drags a handle, keeping the opposite side still and the proportions when `ratio` is given. */
export function resizeCrop(crop: Crop, handle: Handle, dx: number, dy: number, ratio: number | null, image: Size): Crop {
  const right = crop.x + crop.width
  const bottom = crop.y + crop.height
  // Space available from the side that stays still.
  const maxWidth = handle.x < 0 ? right : 1 - crop.x
  const maxHeight = handle.y < 0 ? bottom : 1 - crop.y
  let width = clamp(crop.width + dx * handle.x, MIN_SIDE, maxWidth)
  let height = clamp(crop.height + dy * handle.y, MIN_SIDE, maxHeight)
  if (ratio !== null) {
    const relative = (ratio * image.height) / image.width
    // The side that changed the most leads.
    const fromHeight = height * relative
    if (Math.abs(fromHeight - crop.width) > Math.abs(width - crop.width)) width = fromHeight
    width = Math.min(width, maxWidth, maxHeight * relative)
    height = width / relative
  }
  return {
    x: handle.x < 0 ? right - width : crop.x,
    y: handle.y < 0 ? bottom - height : crop.y,
    width,
    height,
  }
}

/** The same area after turning the image clockwise by 90 degrees. */
export const rotateCrop = ({ x, y, width, height }: Crop): Crop => ({ x: 1 - y - height, y: x, width: height, height: width })

export const mirrorCrop = (crop: Crop): Crop => ({ ...crop, x: 1 - crop.x - crop.width })
