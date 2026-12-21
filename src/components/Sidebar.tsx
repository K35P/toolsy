import { ChevronDoubleLeftIcon, ChevronDoubleRightIcon, Cog6ToothIcon, PhotoIcon, ShieldCheckIcon } from '@heroicons/react/24/outline'
import type { ReactNode } from 'react'
import { NavLink } from 'react-router'
import { useGlobalContext } from '@/context/GlobalContext'
import { availableTools, upcomingTools, type Icon } from '@/tools'
import Logo from './Logo'

export default function Sidebar() {
  const { isSidebarCollapsed: collapsed, toggleSidebar } = useGlobalContext()
  const ToggleIcon = collapsed ? ChevronDoubleRightIcon : ChevronDoubleLeftIcon
  const row = `flex h-10 w-full items-center gap-3 rounded-xl px-3 ${collapsed ? 'justify-center' : ''}`

  const link = (label: string, ItemIcon: Icon, to: string) => (
    <NavLink
      key={to}
      to={to}
      title={collapsed ? label : undefined}
      aria-label={label}
      draggable={false}
      className={({ isActive }) =>
        `${row} transition-colors ${isActive ? 'bg-white font-semibold shadow-card [&_svg]:text-mint-600' : 'text-[#3c404b] hover:bg-white/60'}`
      }
    >
      <ItemIcon className="size-5 shrink-0" />
      {!collapsed && label}
    </NavLink>
  )

  const heading = (text: ReactNode) =>
    collapsed ? <hr className="mx-3 my-2 border-line" /> : <p className="px-3 pb-1 pt-5 text-xs text-muted">{text}</p>

  return (
    <aside className={`flex shrink-0 flex-col overflow-y-auto overflow-x-hidden px-3 pb-5 transition-[width] duration-200 ${collapsed ? 'w-[72px]' : 'w-56'}`}>
      <div className={`mb-4 flex items-center gap-2.5 ${collapsed ? 'flex-col' : 'pl-3'}`}>
        <Logo />
        {!collapsed && <span className="flex-1 text-2xl font-bold tracking-tight">Toolsy</span>}
        <button
          onClick={toggleSidebar}
          aria-label={collapsed ? 'Espandi barra laterale' : 'Comprimi barra laterale'}
          title={collapsed ? 'Espandi' : 'Comprimi'}
          className="btn-icon"
        >
          <ToggleIcon className="size-4" />
        </button>
      </div>

      <nav aria-label="Navigazione principale" className="flex flex-1 flex-col gap-1">
        {availableTools.map((tool) => link(tool.name, tool.icon, tool.path))}
        {link('I miei file', PhotoIcon, '/files')}

        {heading('In arrivo')}
        {upcomingTools.map(({ name, icon: ItemIcon }) => (
          <div key={name} aria-disabled="true" title={collapsed ? `${name} (in arrivo)` : undefined} className={`${row} h-9 text-muted`}>
            <ItemIcon className="size-5 shrink-0 opacity-50" />
            {!collapsed && name}
          </div>
        ))}

        <div className="mt-auto pt-4">{link('Impostazioni', Cog6ToothIcon, '/settings')}</div>
      </nav>

      {!collapsed && (
        <p className="mt-3 flex items-center gap-2 px-3 text-xs text-muted">
          <ShieldCheckIcon className="size-4 shrink-0 text-mint-600" />
          Tutto resta in locale
        </p>
      )}
    </aside>
  )
}
