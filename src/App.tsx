import { Navigate, Route, Routes } from 'react-router'
import DropOverlay from './components/DropOverlay'
import Sidebar from './components/Sidebar'
import TopBar from './components/TopBar'
import Compress from './pages/Compress'
import Convert from './pages/Convert'
import Edit from './pages/Edit/Edit'
import Metadata from './pages/Metadata/Metadata'
import MyFiles from './pages/MyFiles/MyFiles'
import Pdf from './pages/Pdf/Pdf'
import Resize from './pages/Resize'
import Settings from './pages/Settings/Settings'

export default function App() {
  return (
    <div className="flex h-full flex-col">
      <TopBar />
      <div className="flex min-h-0 flex-1">
        <Sidebar />
        <main className="min-w-0 flex-1 overflow-y-auto px-6 pb-6">
          <div className="mx-auto h-full max-w-[1200px]">
            <Routes>
              <Route path="/" element={<Convert />} />
              <Route path="/compress" element={<Compress />} />
              <Route path="/resize" element={<Resize />} />
              <Route path="/edit" element={<Edit />} />
              <Route path="/metadata" element={<Metadata />} />
              <Route path="/pdf" element={<Pdf />} />
              <Route path="/files" element={<MyFiles />} />
              <Route path="/settings" element={<Settings />} />
              <Route path="*" element={<Navigate to="/" replace />} />
            </Routes>
          </div>
        </main>
      </div>
      <DropOverlay />
    </div>
  )
}
