import { ArrowDownCircleIcon, ChevronDoubleLeftIcon, ChevronDoubleRightIcon, Cog6ToothIcon, PhotoIcon, ShieldCheckIcon } from '@heroicons/react/24/outline'
import { NavLink } from 'react-router'
import { useGlobalContext } from '@/context/GlobalContext'
import { useUpdate } from '@/context/UpdateContext'
import { useMessages } from '@/i18n'
import { availableTools, type Icon } from '@/tools'
import Logo from './Logo'
import UpdateButton from './UpdateButton'

export default function Sidebar() {
  const t = useMessages()
  const { isSidebarCollapsed: collapsed, toggleSidebar } = useGlobalContext()
  const update = useUpdate()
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
        `${row} transition-colors ${isActive ? 'bg-surface font-semibold shadow-card [&_svg]:text-mint-600' : 'text-ink/80 hover:bg-surface/60'}`
      }
    >
      <ItemIcon className="size-5 shrink-0" />
      {!collapsed && label}
    </NavLink>
  )

  return (
    <aside className={`flex shrink-0 flex-col overflow-y-auto overflow-x-hidden px-3 pb-5 transition-[width] duration-200 ${collapsed ? 'w-[72px]' : 'w-56'}`}>
      <div className={`mb-4 flex items-center gap-2.5 ${collapsed ? 'flex-col' : 'pl-3'}`}>
        <Logo />
        {!collapsed && <span className="flex-1 text-2xl font-bold tracking-tight">Toolsy</span>}
        <button
          onClick={toggleSidebar}
          aria-label={collapsed ? t.nav.expand : t.nav.collapse}
          title={collapsed ? t.nav.expand : t.nav.collapse}
          className="btn-icon"
        >
          <ToggleIcon className="size-4" />
        </button>
      </div>

      <nav aria-label={t.nav.label} className="flex flex-1 flex-col gap-1">
        {availableTools.map((tool) => link(tool.id === 'pdf' ? 'PDF' : t.nav[tool.id], tool.icon, tool.path))}
        {link(t.nav.files, PhotoIcon, '/files')}

        <div className="mt-auto pt-4">
          {update.version &&
            (collapsed ? (
              // The rest of the update goes on in the settings.
              <NavLink
                to="/settings"
                title={t.updates.available(update.version)}
                aria-label={t.updates.available(update.version)}
                draggable={false}
                className={`${row} mb-1 text-mint-600 hover:bg-surface/60`}
              >
                <ArrowDownCircleIcon className="size-5 shrink-0" />
              </NavLink>
            ) : (
              <section aria-label={t.updates.title} className="card mb-3 p-3">
                <p role="status" className="text-xs font-medium">{t.updates.available(update.version)}</p>
                {update.error && <p role="alert" title={update.error} className="mt-1 text-xs text-danger">{update.error.split(':')[0]}</p>}
                <UpdateButton className="mt-2 w-full px-3 py-1.5" />
              </section>
            ))}
          {link(t.nav.settings, Cog6ToothIcon, '/settings')}
        </div>
      </nav>

      {!collapsed && (
        <p className="mt-3 flex items-center gap-2 px-3 text-xs text-muted">
          <ShieldCheckIcon className="size-4 shrink-0 text-mint-600" />
          {t.nav.local}
        </p>
      )}
    </aside>
  )
}
