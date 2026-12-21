import { useSyncExternalStore } from 'react'
import de from './de'
import en, { type Messages } from './en'
import es from './es'
import fr from './fr'
import it from './it'

const dictionaries = { it, en, es, fr, de } satisfies Record<string, Messages>

export type Language = keyof typeof dictionaries

/** Every language is listed with its own name, so that it can always be found. */
export const LANGUAGES: { value: Language; label: string }[] = [
  { value: 'de', label: 'Deutsch' },
  { value: 'en', label: 'English' },
  { value: 'es', label: 'Español' },
  { value: 'fr', label: 'Français' },
  { value: 'it', label: 'Italiano' },
]

const isLanguage = (value: string): value is Language => Object.hasOwn(dictionaries, value)

const systemLanguage = (): Language =>
  navigator.languages.map((tag) => tag.split('-')[0]).find(isLanguage) ?? 'en'

let current: Language = systemLanguage()
const listeners = new Set<() => void>()

/** Anything that is not a known language, such as "system", follows the operating system. */
export function applyLanguage(preference: string) {
  current = isLanguage(preference) ? preference : systemLanguage()
  document.documentElement.lang = current
  listeners.forEach((listener) => listener())
}

/** For code that runs outside of rendering. Components need `useMessages`. */
export const messages = (): Messages => dictionaries[current]

/** Also for `Intl`, to format numbers and dates. */
export const language = () => current

const subscribe = (listener: () => void) => {
  listeners.add(listener)
  return () => void listeners.delete(listener)
}

/** Texts in the current language. The component is drawn again when it changes. */
export const useMessages = () => useSyncExternalStore(subscribe, messages)
