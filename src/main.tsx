import React from 'react'
import ReactDOM from 'react-dom/client'
import { BrowserRouter } from 'react-router'
import App from './App'
import { GlobalProvider } from './context/GlobalContext'
import { CompressProvider } from './tools/compress'
import { ConvertProvider } from './tools/convert'
import './index.css'

ReactDOM.createRoot(document.getElementById('root') as HTMLElement).render(
  <React.StrictMode>
    <GlobalProvider>
      <ConvertProvider>
        <CompressProvider>
          <BrowserRouter>
            <App />
          </BrowserRouter>
        </CompressProvider>
      </ConvertProvider>
    </GlobalProvider>
  </React.StrictMode>,
)
