import WindowsButtons from './WindowsButtons'

// Draggable strip that also leaves room for the macOS traffic lights.
export default function TopBar() {
  return (
    <div className="flex h-10 shrink-0">
      <div className="flex-1" data-tauri-drag-region />
      <WindowsButtons />
    </div>
  )
}
