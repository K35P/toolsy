import { useEffect, useRef } from 'react'
import { desktopApi } from '@/api/desktop'
import { useQueue } from '@/context/QueueContext'
import { errorMessage } from '@/utils/fileManager'
import { hasShortcutModifier } from '@/utils/platform'
import DropZone from './DropZone'
import FileList from './FileList'
import OptionsPanel from './OptionsPanel'
import RecentStrip from './RecentStrip'

export default function Convert() {
  const { items, notice, setNotice, addFiles, convert } = useQueue()

  const chooseFiles = async () => {
    try {
      const paths = await desktopApi.selectImages()
      if (paths.length > 0) addFiles(paths)
    } catch (error) {
      setNotice(errorMessage(error, 'Impossibile aprire la selezione dei file.'))
    }
  }

  const handleKey = (event: KeyboardEvent) => {
    if (!hasShortcutModifier(event) || event.repeat) return
    if (event.key === 'o') {
      event.preventDefault()
      void chooseFiles()
    } else if (event.key === 'Enter') {
      event.preventDefault()
      void convert()
    }
  }
  const latestHandleKey = useRef(handleKey)
  latestHandleKey.current = handleKey

  useEffect(() => {
    const listener = (event: KeyboardEvent) => latestHandleKey.current(event)
    window.addEventListener('keydown', listener)
    return () => window.removeEventListener('keydown', listener)
  }, [])

  return (
    <div className="flex h-full min-h-[520px] flex-col">
      <h1 className="page-title mb-5">Converti immagini</h1>
      <div className="flex min-h-0 flex-1 gap-5">
        <div className="flex min-h-0 min-w-0 flex-1 flex-col">
          {items.length === 0 ? <DropZone onChoose={chooseFiles} /> : <FileList onChoose={chooseFiles} />}
          {notice && <p role="alert" className="mt-3 px-1 text-red-700">{notice}</p>}
          {items.length === 0 && <RecentStrip />}
        </div>
        <OptionsPanel />
      </div>
    </div>
  )
}
