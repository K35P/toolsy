import { ArrowDownTrayIcon } from '@heroicons/react/24/outline'
import { useEffect, useRef, useState } from 'react'
import { useLocation, useNavigate } from 'react-router'
import { desktopApi } from '@/api/desktop'
import { useMessages } from '@/i18n'
import { useCompressQueue } from '@/tools/compress'
import { useConvertQueue } from '@/tools/convert'
import { useEdit } from '@/tools/edit'
import { useMetadataQueue } from '@/tools/metadata'
import { usePdf } from '@/tools/pdf'
import { useResizeQueue } from '@/tools/resize'
import { isPdf } from '@/utils/fileManager'

/**
 * Accepts files dropped anywhere in the window. PDF files go to their tool, unless the
 * current one accepts them, and pages that are not tools hand images to the converter.
 */
export default function DropOverlay() {
  const t = useMessages()
  const convert = useConvertQueue()
  const compress = useCompressQueue()
  const resize = useResizeQueue()
  const edit = useEdit()
  const metadata = useMetadataQueue()
  const pdf = usePdf()
  const { pathname } = useLocation()
  const navigate = useNavigate()
  const [isDragging, setIsDragging] = useState(false)

  const handleDrop = (paths: string[]) => {
    if (pathname === '/compress') return void compress.addFiles(paths)
    if (pathname === '/pdf' || paths.some(isPdf)) {
      void pdf.addFiles(paths)
      return void navigate('/pdf')
    }
    if (pathname === '/resize') return resize.addFiles(paths)
    if (pathname === '/edit') return edit.addFiles(paths)
    if (pathname === '/metadata') return metadata.addFiles(paths)
    convert.addFiles(paths)
    void navigate('/')
  }

  // The native listener is registered once, but must always call the latest handler.
  const latestHandler = useRef(handleDrop)
  latestHandler.current = handleDrop

  useEffect(() => {
    if (!desktopApi.isAvailable) return
    const unlisten = desktopApi.onFileDrop({
      onHover: setIsDragging,
      onDrop: (paths) => latestHandler.current(paths),
    })
    return () => {
      void unlisten.then((stop) => stop())
    }
  }, [])

  if (!isDragging) return null

  return (
    <div className="pointer-events-none fixed inset-3 z-50 grid place-items-center rounded-3xl border-2 border-dashed border-mint-600 bg-mint-100/90">
      <p className="flex flex-col items-center gap-3 text-2xl font-bold tracking-tight">
        <ArrowDownTrayIcon className="size-10 text-mint-600" />
        {t.common.dropHere}
      </p>
    </div>
  )
}
