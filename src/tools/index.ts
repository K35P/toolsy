import {
  ArrowPathIcon,
  ArrowsPointingInIcon,
  DocumentTextIcon,
  PencilSquareIcon,
  ViewfinderCircleIcon,
} from '@heroicons/react/24/outline'

export type Icon = typeof ArrowPathIcon

export const availableTools: { name: string; icon: Icon; path: string }[] = [
  { name: 'Converti', icon: ArrowPathIcon, path: '/' },
  { name: 'Comprimi', icon: ArrowsPointingInIcon, path: '/compress' },
  { name: 'Ridimensiona', icon: ViewfinderCircleIcon, path: '/resize' },
  { name: 'PDF', icon: DocumentTextIcon, path: '/pdf' },
]

export const upcomingTools: { name: string; icon: Icon }[] = [
  { name: 'Modifica', icon: PencilSquareIcon },
]
