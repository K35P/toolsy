interface NumberFieldProps {
  label: string
  unit: string
  /** 0 is shown as an empty field. */
  value: number
  onChange: (value: number) => void
  placeholder?: string
}

export default function NumberField({ label, unit, value, onChange, placeholder }: NumberFieldProps) {
  return (
    <label className="block">
      <span className="mb-1.5 block text-xs text-muted">{label}</span>
      <span className="relative block">
        <input
          inputMode="numeric"
          value={value || ''}
          placeholder={placeholder}
          onChange={(event) => onChange(Number(event.target.value.replace(/\D/g, '').slice(0, 7)))}
          className="field w-full pr-10 tabular-nums"
        />
        <span className="pointer-events-none absolute right-3 top-1/2 -translate-y-1/2 text-muted">{unit}</span>
      </span>
    </label>
  )
}
