import {
  ArrowPathIcon,
  ArrowsPointingInIcon,
  DocumentTextIcon,
  PencilSquareIcon,
  TagIcon,
  ViewfinderCircleIcon,
} from '@heroicons/react/24/outline'

export type Icon = typeof ArrowPathIcon

type ToolId = 'convert' | 'compress' | 'resize' | 'edit' | 'metadata' | 'pdf'

export const availableTools: { id: ToolId; icon: Icon; path: string }[] = [
  { id: 'convert', icon: ArrowPathIcon, path: '/' },
  { id: 'compress', icon: ArrowsPointingInIcon, path: '/compress' },
  { id: 'resize', icon: ViewfinderCircleIcon, path: '/resize' },
  { id: 'edit', icon: PencilSquareIcon, path: '/edit' },
  { id: 'metadata', icon: TagIcon, path: '/metadata' },
  { id: 'pdf', icon: DocumentTextIcon, path: '/pdf' },
]
