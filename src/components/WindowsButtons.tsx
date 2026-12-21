import { MinusIcon, StopIcon, XMarkIcon } from '@heroicons/react/24/outline'
import { desktopApi } from '@/api/desktop'

export default function WindowsButtons() {
  if (desktopApi.platform === 'darwin') return null

  const button = 'grid h-9 w-12 place-items-center transition-colors'

  return (
    <div className="flex">
      <button onClick={() => desktopApi.minimize()} aria-label="Minimizza finestra" title="Minimizza" className={`${button} hover:bg-black/5`}>
        <MinusIcon className="size-4" />
      </button>
      <button onClick={() => desktopApi.maximize()} aria-label="Massimizza o ripristina finestra" title="Massimizza o ripristina" className={`${button} hover:bg-black/5`}>
        <StopIcon className="size-4" />
      </button>
      <button onClick={() => desktopApi.close()} aria-label="Chiudi finestra" title="Chiudi" className={`${button} hover:bg-red-600 hover:text-white`}>
        <XMarkIcon className="size-4" />
      </button>
    </div>
  )
}
