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
]

export const upcomingTools: { name: string; icon: Icon }[] = [
  { name: 'Comprimi', icon: ArrowsPointingInIcon },
  { name: 'Ridimensiona', icon: ViewfinderCircleIcon },
  { name: 'Modifica', icon: PencilSquareIcon },
  { name: 'PDF', icon: DocumentTextIcon },
]
