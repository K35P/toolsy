const color = (name) => `rgb(var(--${name}) / <alpha-value>)`

/** @type {import('tailwindcss').Config} */
export default {
  content: ['./index.html', './src/**/*.{js,ts,jsx,tsx}'],
  theme: {
    extend: {
      // Defined in src/index.css, for the light and the dark theme.
      colors: {
        ink: color('ink'),
        'on-ink': color('on-ink'),
        muted: color('muted'),
        line: color('line'),
        surface: color('surface'),
        edge: color('edge'),
        well: color('well'),
        danger: color('danger'),
        warn: { 100: color('warn-100'), 700: color('warn-700') },
        mint: Object.fromEntries([50, 100, 200, 300, 500, 600, 700].map((shade) => [shade, color(`mint-${shade}`)])),
      },
      boxShadow: { card: 'var(--shadow-card)' },
      borderRadius: { card: '20px' },
    },
  },
  plugins: [],
}
