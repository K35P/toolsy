import { useId, type CSSProperties } from 'react'

interface SliderProps {
  label: string
  value: number
  onChange: (value: number) => void
  min?: number
  disabled?: boolean
  /** Shown instead of the percentage. */
  valueLabel?: string
}

/** Percentage, up to 100. */
export default function Slider({ label, value, onChange, min = 1, disabled = false, valueLabel }: SliderProps) {
  const id = useId()
  return (
    <>
      <div className="flex justify-between">
        <label htmlFor={id} className="font-semibold">{label}</label>
        <output htmlFor={id} className="tabular-nums">{valueLabel ?? `${value}%`}</output>
      </div>
      <input
        id={id}
        type="range"
        min={min}
        max={100}
        disabled={disabled}
        value={value}
        onChange={(event) => onChange(Number(event.target.value))}
        style={{ '--value': `${((value - min) / (100 - min)) * 100}%` } as CSSProperties}
        className="range mt-3 w-full"
      />
    </>
  )
}
