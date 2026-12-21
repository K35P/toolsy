import { useUpdate } from '@/context/UpdateContext'
import { useMessages } from '@/i18n'

/** Next step of the update: check, download or restart. */
export default function UpdateButton({ className = '' }: { className?: string }) {
  const t = useMessages()
  const { status, progress, check, download, install } = useUpdate()
  const percent = `${Math.round(progress * 100)}%`

  const [label, action] = {
    idle: [t.updates.check, check],
    current: [t.updates.check, check],
    checking: [t.updates.checking, undefined],
    available: [t.updates.update, download],
    downloading: [`${t.updates.downloading} ${percent}`, undefined],
    ready: [t.updates.restart, install],
    installing: [t.updates.installing, undefined],
  }[status] as [string, (() => Promise<void>) | undefined]

  return (
    <button
      onClick={action}
      disabled={!action}
      className={`relative overflow-hidden ${status === 'available' || status === 'ready' ? 'btn-mint' : 'btn-soft'} ${className}`}
    >
      {status === 'downloading' && (
        <span className="absolute inset-y-0 left-0 bg-mint-300 transition-[width] duration-300" style={{ width: percent }} />
      )}
      <span className="relative tabular-nums">{label}</span>
    </button>
  )
}
