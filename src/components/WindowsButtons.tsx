import { MinusIcon, StopIcon, XMarkIcon } from '@heroicons/react/24/outline'
import { desktopApi } from '@/api/desktop'
import { useMessages } from '@/i18n'

export default function WindowsButtons() {
  const t = useMessages()
  if (desktopApi.platform === 'darwin') return null

  const button = 'grid h-9 w-12 place-items-center transition-colors'

  return (
    <div className="flex">
      <button onClick={() => desktopApi.minimize()} aria-label={t.window.minimize} title={t.window.minimize} className={`${button} hover:bg-ink/5`}>
        <MinusIcon className="size-4" />
      </button>
      <button onClick={() => desktopApi.maximize()} aria-label={t.window.maximize} title={t.window.maximize} className={`${button} hover:bg-ink/5`}>
        <StopIcon className="size-4" />
      </button>
      <button onClick={() => desktopApi.close()} aria-label={t.window.close} title={t.window.close} className={`${button} hover:bg-red-600 hover:text-white`}>
        <XMarkIcon className="size-4" />
      </button>
    </div>
  )
}
