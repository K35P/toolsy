import Slider from './Slider'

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
      <Slider label="Qualità" value={value} onChange={onChange} disabled={disabled} valueLabel={valueLabel} />
      <div className="mt-1.5 flex justify-between text-xs text-muted">
        <span>Più leggero</span>
        <span>Più nitido</span>
      </div>
    </div>
  )
}
