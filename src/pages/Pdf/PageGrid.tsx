import { ArrowUturnRightIcon, XMarkIcon } from '@heroicons/react/24/outline'
import { useEffect, useRef, useState, type KeyboardEvent, type PointerEvent } from 'react'
import Thumbnail from '@/components/Thumbnail'
import { useMessages } from '@/i18n'
import { usePdf, type PdfPage } from '@/tools/pdf'
import { fileName } from '@/utils/fileManager'

/** Movement, in pixels, that turns a click into a drag. */
const DRAG_THRESHOLD = 6

export default function PageGrid() {
  const t = useMessages()
  const { pages, progress, movePage, rotatePages, removePage } = usePdf()
  const isBusy = progress !== null
  const list = useRef<HTMLUListElement>(null)
  const start = useRef<{ id: number; x: number; y: number } | null>(null)
  const [draggedId, setDraggedId] = useState<number | null>(null)
  const movedId = useRef<number | null>(null)

  // Moving a tile takes it out of the document for a moment, and the focus with it.
  useEffect(() => {
    if (movedId.current === null) return
    list.current?.querySelector<HTMLElement>(`[data-page-id="${movedId.current}"]`)?.focus()
    movedId.current = null
  }, [pages])

  // Pointer events, because the window intercepts HTML drag and drop to receive files.
  const handlePointerDown = (event: PointerEvent, id: number) => {
    if (isBusy || event.button !== 0 || (event.target as Element).closest('button')) return
    start.current = { id, x: event.clientX, y: event.clientY }
    list.current?.setPointerCapture(event.pointerId)
  }

  const handlePointerMove = (event: PointerEvent) => {
    if (!start.current) return
    const { id, x, y } = start.current
    if (draggedId === null && Math.hypot(event.clientX - x, event.clientY - y) < DRAG_THRESHOLD) return
    setDraggedId(id)
    const target = document.elementFromPoint(event.clientX, event.clientY)?.closest<HTMLElement>('[data-page-id]')
    const position = pages.findIndex((page) => page.id === Number(target?.dataset.pageId))
    if (position >= 0) movePage(id, position)
  }

  const stopDragging = () => {
    start.current = null
    setDraggedId(null)
  }

  const handleKeyDown = (event: KeyboardEvent, page: PdfPage, position: number) => {
    if (isBusy || event.target !== event.currentTarget || event.metaKey || event.ctrlKey) return
    const step = { ArrowLeft: -1, ArrowRight: 1 }[event.key]
    if (step) {
      movedId.current = page.id
      movePage(page.id, position + step)
    } else if (event.key === 'r') rotatePages([page.id])
    else if (event.key === 'Delete' || event.key === 'Backspace') removePage(page.id)
    else return
    event.preventDefault()
  }

  return (
    <ul
      ref={list}
      onPointerMove={handlePointerMove}
      onPointerUp={stopDragging}
      onPointerCancel={stopDragging}
      className={`grid min-h-0 flex-1 auto-rows-min grid-cols-[repeat(auto-fill,minmax(110px,1fr))] gap-3 overflow-y-auto p-4 ${draggedId !== null ? 'cursor-grabbing' : ''}`}
    >
      {pages.map((page, position) => {
        const name = fileName(page.path)
        const label = page.page === null ? name : t.pdf.page(name, page.page + 1)
        return (
          <li
            key={page.id}
            data-page-id={page.id}
            tabIndex={0}
            aria-label={`${position + 1}: ${label}`}
            title={`${label}\n${t.pdf.dragHint}`}
            onPointerDown={(event) => handlePointerDown(event, page.id)}
            onKeyDown={(event) => handleKeyDown(event, page, position)}
            className={`group relative min-w-0 rounded-2xl border bg-surface/80 p-2 transition-colors ${
              draggedId === null ? 'cursor-grab' : ''
            } ${draggedId === page.id ? 'border-mint-500 bg-mint-50 opacity-70' : 'border-line hover:border-mint-300'}`}
          >
            <div className="relative aspect-square overflow-hidden rounded-xl bg-well">
              <div className="absolute inset-2 transition-transform duration-200" style={{ rotate: `${page.rotation}deg` }}>
                <Thumbnail path={page.path} page={page.page ?? undefined} isWhole className="size-full" />
              </div>
            </div>
            <p className="mt-1.5 flex items-center gap-1.5 text-xs">
              <span className="grid h-5 min-w-5 place-items-center rounded-md bg-ink px-1 font-semibold tabular-nums text-on-ink">
                {position + 1}
              </span>
              <span className="truncate text-muted">{name}</span>
            </p>
            <div className="absolute right-3 top-3 flex gap-1 opacity-0 transition-opacity focus-within:opacity-100 group-hover:opacity-100">
              <button
                onClick={() => rotatePages([page.id])}
                disabled={isBusy}
                aria-label={`${t.common.rotate}: ${label}`}
                title={t.common.rotate}
                className="btn-icon size-7 bg-surface/95 shadow"
              >
                <ArrowUturnRightIcon className="size-3.5" />
              </button>
              <button
                onClick={() => removePage(page.id)}
                disabled={isBusy}
                aria-label={t.common.removeFile(label)}
                title={t.common.remove}
                className="btn-icon size-7 bg-surface/95 shadow"
              >
                <XMarkIcon className="size-3.5" />
              </button>
            </div>
          </li>
        )
      })}
    </ul>
  )
}
