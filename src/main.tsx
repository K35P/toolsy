import React from 'react'
import ReactDOM from 'react-dom/client'
import { BrowserRouter } from 'react-router'
import App from './App'
import { GlobalProvider } from './context/GlobalContext'
import { UpdateProvider } from './context/UpdateContext'
import { CompressProvider } from './tools/compress'
import { ConvertProvider } from './tools/convert'
import { EditProvider } from './tools/edit'
import { MetadataProvider } from './tools/metadata'
import { PdfProvider } from './tools/pdf'
import { ResizeProvider } from './tools/resize'
import './index.css'

const providers = [
  GlobalProvider,
  UpdateProvider,
  ConvertProvider,
  CompressProvider,
  ResizeProvider,
  EditProvider,
  MetadataProvider,
  PdfProvider,
  BrowserRouter,
]

ReactDOM.createRoot(document.getElementById('root') as HTMLElement).render(
  <React.StrictMode>
    {providers.reduceRight((children, Provider) => <Provider>{children}</Provider>, <App />)}
  </React.StrictMode>,
)
