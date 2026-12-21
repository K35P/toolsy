import type { CSSProperties } from 'react'

interface QualitySliderProps {
  value: number
  onChange: (value: number) => void
  disabled?: boolean
  /** Shown instead of the percentage. */
  valueLabel?: string
}

export default function QualitySlider({ value, onChange, disabled = false, valueLabel }: QualitySliderProps) {
  return (
    <div className={disabled ? 'opacity-40' : ''}>
      <div className="flex justify-between">
        <label htmlFor="quality" className="font-semibold">Qualità</label>
        <output htmlFor="quality" className="tabular-nums">{valueLabel ?? `${value}%`}</output>
      </div>
      <input
        id="quality"
        type="range"
        min={1}
        max={100}
        disabled={disabled}
        value={value}
        onChange={(event) => onChange(Number(event.target.value))}
        style={{ '--value': `${((value - 1) / 99) * 100}%` } as CSSProperties}
        className="range mt-3 w-full"
      />
      <div className="mt-1.5 flex justify-between text-xs text-muted">
        <span>Più leggero</span>
        <span>Più nitido</span>
      </div>
    </div>
  )
}
