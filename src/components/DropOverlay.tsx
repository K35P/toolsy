import { ArrowDownTrayIcon } from '@heroicons/react/24/outline'
import { useEffect, useRef, useState } from 'react'
import { useNavigate } from 'react-router'
import { desktopApi } from '@/api/desktop'
import { useQueue } from '@/context/QueueContext'

/** Accepts files dropped anywhere in the window and opens the converter. */
export default function DropOverlay() {
  const { addFiles } = useQueue()
  const navigate = useNavigate()
  const [isDragging, setIsDragging] = useState(false)

  const handleDrop = (paths: string[]) => {
    addFiles(paths)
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
        Rilascia per aggiungere
      </p>
    </div>
  )
}
