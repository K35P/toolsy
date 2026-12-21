import { shortcutKey } from '@/utils/platform'

interface RunButtonProps {
  label: string
  onClick: () => void
  disabled: boolean
  /** From 0 to 1 while running, otherwise null. */
  progress: number | null
}

export default function RunButton({ label, onClick, disabled, progress }: RunButtonProps) {
  return (
    <button
      onClick={onClick}
      disabled={disabled || progress !== null}
      title={`${shortcutKey}↵`}
      className="btn-primary relative mt-5 w-full overflow-hidden"
    >
      {progress !== null && (
        <span
          className="absolute inset-y-0 left-0 bg-surface/25 transition-[width] duration-300"
          style={{ width: `${progress * 100}%` }}
        />
      )}
      <span className="relative">{label}</span>
    </button>
  )
}
