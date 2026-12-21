/** @type {import('tailwindcss').Config} */
export default {
  content: ['./index.html', './src/**/*.{js,ts,jsx,tsx}'],
  theme: {
    extend: {
      colors: {
        ink: '#0c0d10',
        muted: '#5f6472',
        line: '#e2e3ea',
        mint: { 50: '#effcf8', 100: '#d5f7ee', 200: '#b0f0e0', 300: '#8ae6d2', 500: '#12b886', 600: '#0a8f69', 700: '#086b50' },
      },
      boxShadow: {
        card: '0 1px 2px rgba(20,22,40,.04), 0 8px 24px -12px rgba(20,22,40,.10)',
      },
      borderRadius: { card: '20px' },
    },
  },
  plugins: [],
}
