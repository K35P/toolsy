interface ChoiceGroupProps<Value extends string> {
  /** Unique in the page: it groups the radio buttons. */
  name: string
  label: string
  choices: { value: Value; label: string }[]
  /** Null when no choice matches the current values. */
  value: Value | null
  onChange: (value: Value) => void
  /** Out of 6 columns. */
  span?: (index: number) => 2 | 3
}

/** Radio buttons drawn as tiles. */
export default function ChoiceGroup<Value extends string>({
  name,
  label,
  choices,
  value,
  onChange,
  span = () => 3,
}: ChoiceGroupProps<Value>) {
  return (
    <div role="radiogroup" aria-label={label} className="grid grid-cols-6 gap-2">
      {choices.map((choice, index) => (
        <label key={choice.value} className={`cursor-pointer ${span(index) === 2 ? 'col-span-2' : 'col-span-3'}`}>
          <input
            type="radio"
            name={name}
            checked={value === choice.value}
            onChange={() => onChange(choice.value)}
            className="peer sr-only"
          />
          <span className="grid h-10 place-items-center rounded-xl border border-line bg-surface/80 text-xs font-semibold transition-colors hover:border-mint-500 peer-checked:border-mint-500 peer-checked:bg-mint-100 peer-checked:text-mint-700 peer-focus-visible:ring-2 peer-focus-visible:ring-mint-500 peer-disabled:opacity-50">
            {choice.label}
          </span>
        </label>
      ))}
    </div>
  )
}
