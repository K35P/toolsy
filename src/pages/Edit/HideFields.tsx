import { PlusIcon, TrashIcon } from '@heroicons/react/24/outline'
import ChoiceGroup from '@/components/ChoiceGroup'
import { useMessages } from '@/i18n'
import type { HideStyle } from '@/types/desktop-api'

interface HideFieldsProps {
  style: HideStyle
  onStyle: (style: HideStyle) => void
  onAdd: () => void
  /** Missing when no area is selected. */
  onRemove?: () => void
}

export default function HideFields({ style, onStyle, onAdd, onRemove }: HideFieldsProps) {
  const t = useMessages()
  return (
    <>
      <ChoiceGroup
        name="hide-style"
        label={t.edit.hideWith}
        choices={[
          { value: 'solid', label: t.edit.solid },
          { value: 'pixels', label: t.edit.pixels },
          { value: 'blur', label: t.edit.blur },
        ]}
        value={style}
        onChange={onStyle}
        span={() => 2}
      />
      <p className="mt-3 text-xs text-muted">{t.edit.hideHint}</p>
      {style !== 'solid' && <p className="mt-2 text-xs text-warn-700">{t.edit.hideWarning}</p>}
      <div className="mt-3 grid grid-cols-2 gap-2">
        <button type="button" onClick={onAdd} className="btn-soft px-2 py-1.5">
          <PlusIcon className="size-4" /> {t.common.add}
        </button>
        <button type="button" onClick={onRemove} disabled={!onRemove} className="btn-soft px-2 py-1.5">
          <TrashIcon className="size-4" /> {t.common.remove}
        </button>
      </div>
    </>
  )
}
