import { EyeIcon, EyeSlashIcon } from '@heroicons/react/24/outline'
import { useState } from 'react'
import { useMessages } from '@/i18n'

interface PasswordFieldProps {
  label: string
  value: string
  onChange: (value: string) => void
  placeholder?: string
  autoFocus?: boolean
}

/** Can be shown while typing: a mistyped password would lock the user out of the file. */
export default function PasswordField({ label, value, onChange, placeholder, autoFocus }: PasswordFieldProps) {
  const t = useMessages()
  const [isVisible, setIsVisible] = useState(false)
  const Icon = isVisible ? EyeSlashIcon : EyeIcon

  return (
    <label className="block">
      <span className="mb-1.5 block text-xs text-muted">{label}</span>
      <span className="relative block">
        <input
          type={isVisible ? 'text' : 'password'}
          value={value}
          maxLength={127}
          placeholder={placeholder}
          autoFocus={autoFocus}
          autoComplete="off"
          autoCapitalize="off"
          autoCorrect="off"
          spellCheck={false}
          onChange={(event) => onChange(event.target.value)}
          className="field w-full pr-11"
        />
        <button
          type="button"
          onClick={() => setIsVisible(!isVisible)}
          aria-label={isVisible ? t.pdf.hidePassword : t.pdf.showPassword}
          title={isVisible ? t.pdf.hidePassword : t.pdf.showPassword}
          className="btn-icon absolute right-1.5 top-1/2 -translate-y-1/2"
        >
          <Icon className="size-4" />
        </button>
      </span>
    </label>
  )
}
