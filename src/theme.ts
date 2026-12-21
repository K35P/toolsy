export const THEMES = ['system', 'light', 'dark'] as const
export type Theme = (typeof THEMES)[number]

const systemDark = window.matchMedia('(prefers-color-scheme: dark)')
let current: string = 'system'

const update = () => {
  document.documentElement.dataset.theme =
    current === 'dark' || (current !== 'light' && systemDark.matches) ? 'dark' : 'light'
}

systemDark.addEventListener('change', update)

/** Anything other than "light" and "dark" follows the operating system. */
export function applyTheme(preference: string) {
  current = preference
  update()
}
