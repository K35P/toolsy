import {
  ArrowPathIcon,
  ArrowsPointingInIcon,
  DocumentTextIcon,
  PencilSquareIcon,
  TagIcon,
  ViewfinderCircleIcon,
} from '@heroicons/react/24/outline'

export type Icon = typeof ArrowPathIcon

export const availableTools: { name: string; icon: Icon; path: string }[] = [
  { name: 'Converti', icon: ArrowPathIcon, path: '/' },
  { name: 'Comprimi', icon: ArrowsPointingInIcon, path: '/compress' },
  { name: 'Ridimensiona', icon: ViewfinderCircleIcon, path: '/resize' },
  { name: 'Modifica', icon: PencilSquareIcon, path: '/edit' },
  { name: 'PDF', icon: DocumentTextIcon, path: '/pdf' },
]

export const upcomingTools: { name: string; icon: Icon }[] = [
  { name: 'Metadati', icon: TagIcon },
]
