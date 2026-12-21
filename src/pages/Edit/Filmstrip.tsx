import { CheckIcon, ExclamationTriangleIcon, PlusIcon, XMarkIcon } from '@heroicons/react/24/outline'
import Thumbnail from '@/components/Thumbnail'
import { useMessages } from '@/i18n'
import { useEdit } from '@/tools/edit'
import { fileName } from '@/utils/fileManager'

export default function Filmstrip({ onChoose }: { onChoose: () => void }) {
  const t = useMessages()
  const { items, selected, pending, progress, select, removeItem } = useEdit()

  return (
    <ul aria-label={t.common.images} className="flex shrink-0 gap-2.5 overflow-x-auto border-t border-line px-4 py-3">
      {items.map((item) => {
        const name = fileName(item.path)
        const isSaved = item.result && !pending.includes(item)
        return (
          <li key={item.id} className="group relative shrink-0">
            <button
              onClick={() => select(item.id)}
              aria-current={item === selected}
              aria-label={name}
              title={item.error ? `${name}\n${item.error}` : name}
              className={`block rounded-xl border-2 p-0.5 ${item === selected ? 'border-mint-500' : 'border-transparent'}`}
            >
              <Thumbnail path={item.path} className={`size-12 rounded-lg ${item.isSaving ? 'animate-pulse' : ''}`} />
            </button>
            {(isSaved || item.error) && (
              <span
                className={`pointer-events-none absolute bottom-1 left-1 grid size-4 place-items-center rounded-full text-on-ink ${item.error ? 'bg-danger' : 'bg-mint-600'}`}
              >
                {item.error ? <ExclamationTriangleIcon className="size-3" /> : <CheckIcon aria-label={t.edit.saved} className="size-3" />}
              </span>
            )}
            <button
              onClick={() => removeItem(item.id)}
              disabled={progress !== null}
              aria-label={t.common.removeFile(name)}
              title={t.common.remove}
              className="absolute right-0 top-0 grid size-5 place-items-center rounded-full bg-surface text-muted opacity-0 shadow transition-opacity hover:text-ink focus-visible:opacity-100 group-hover:opacity-100"
            >
              <XMarkIcon className="size-3" />
            </button>
          </li>
        )
      })}
      <li className="shrink-0">
        <button
          onClick={onChoose}
          aria-label={t.common.addImages}
          title={t.common.addImages}
          className="m-0.5 grid size-[52px] place-items-center rounded-xl border border-dashed border-muted/50 text-muted hover:border-mint-500 hover:text-mint-700"
        >
          <PlusIcon className="size-5" />
        </button>
      </li>
    </ul>
  )
}
