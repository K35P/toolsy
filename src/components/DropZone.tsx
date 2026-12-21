import { FolderOpenIcon } from '@heroicons/react/24/outline'
import { useMessages } from '@/i18n'
import { shortcutKey } from '@/utils/platform'

const CARD_STYLES = [
  {
    className: '-rotate-12 translate-x-3 translate-y-1.5 bg-[#ffd9a8] group-hover:-translate-x-0 group-hover:-rotate-[16deg]',
  },
  { className: 'z-10 -translate-y-1 bg-white group-hover:-translate-y-2.5' },
  {
    className: 'rotate-12 -translate-x-3 translate-y-1.5 bg-[#bcd9ff] group-hover:translate-x-0 group-hover:rotate-[16deg]',
  },
]

interface DropZoneProps {
  title: string
  subtitle: string
  /** Labels of the three cards drawn on top. */
  cards: [string, string, string]
  onChoose: () => void
}

/** Empty state of a tool. */
export default function DropZone({ title, subtitle, cards, onChoose }: DropZoneProps) {
  const t = useMessages()
  return (
    <div
      onClick={onChoose}
      className="group flex min-h-80 flex-1 cursor-pointer flex-col items-center justify-center rounded-3xl border border-dashed border-mint-500/60 bg-[image:var(--drop-zone)] p-6 text-center transition-colors hover:border-mint-600"
    >
      <div aria-hidden="true" className="flex">
        {CARD_STYLES.map(({ className }, index) => (
          <span
            key={index}
            className={`grid h-20 w-16 place-items-center rounded-xl border border-white text-xs font-bold text-[#0c0d10] shadow-lg shadow-mint-700/10 transition-transform duration-300 ${className}`}
          >
            {cards[index]}
          </span>
        ))}
      </div>
      <h2 className="mt-6 text-2xl font-bold tracking-tight">{title}</h2>
      <p className="mt-1 text-ink/70">{subtitle}</p>
      <button
        onClick={(event) => {
          event.stopPropagation()
          onChoose()
        }}
        title={`${shortcutKey}O`}
        className="btn-primary mt-5"
      >
        <FolderOpenIcon className="size-5" /> {t.common.chooseFiles}
      </button>
    </div>
  )
}
