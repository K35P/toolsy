import {
  ArrowsRightLeftIcon,
  ArrowsUpDownIcon,
  ArrowUturnRightIcon,
  FolderOpenIcon,
} from '@heroicons/react/24/outline'
import { useEffect, useState } from 'react'
import { desktopApi } from '@/api/desktop'
import ChoiceGroup from '@/components/ChoiceGroup'
import DropZone from '@/components/DropZone'
import RunButton from '@/components/RunButton'
import { messages, useMessages } from '@/i18n'
import { isUnchanged, RATIOS, useEdit, watermarkSource, type Ratio } from '@/tools/edit'
import type { HideStyle, WatermarkSource } from '@/types/desktop-api'
import type { Size } from '@/utils/crop'
import { errorMessage, fileName, RASTER_EXTENSIONS } from '@/utils/fileManager'
import { useShortcuts } from '@/utils/platform'
import Filmstrip from './Filmstrip'
import HiddenAreas from './HiddenAreas'
import HideFields from './HideFields'
import Stage from './Stage'
import WatermarkFields from './WatermarkFields'

/** For who cannot draw it with the pointer. */
const NEW_AREA = { x: 0.35, y: 0.4, width: 0.3, height: 0.2 }

interface Picture {
  url: string
  element: HTMLImageElement
  size: Size
}

/** Loads a picture whenever `key` changes, and frees the previous one. */
function usePicture(key: string | null, load: (key: string) => Promise<{ bytes: BlobPart; size?: Size }>) {
  const [state, setState] = useState<{ key: string; picture?: Picture; error?: string }>()

  useEffect(() => {
    if (key === null) return
    let url = ''
    let active = true
    load(key)
      .then(async ({ bytes, size }) => {
        if (!active) return
        url = URL.createObjectURL(new Blob([bytes]))
        const image = new Image()
        image.src = url
        await image.decode()
        const picture = { url, element: image, size: size ?? { width: image.naturalWidth, height: image.naturalHeight } }
        if (active) setState({ key, picture })
      })
      .catch((error) => active && setState({ key, error: errorMessage(error, messages().failures.preview) }))
    return () => {
      active = false
      URL.revokeObjectURL(url)
    }
    // `load` only depends on the key.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key])

  return state?.key === key ? state : undefined
}

export default function Edit() {
  const t = useMessages()
  const edit = useEdit()
  const { items, selected, watermark, pending, progress, notice, setNotice } = edit
  const [panel, setPanel] = useState<'crop' | 'hide' | 'watermark'>('crop')
  const [hideStyle, setHideStyle] = useState<HideStyle>('solid')
  const [areaId, setAreaId] = useState<number | null>(null)
  const isBusy = progress !== null

  const preview = usePicture(selected?.path ?? null, desktopApi.getEditPreview)
  const source = watermarkSource(watermark)
  const mark = usePicture(source && JSON.stringify(source), async (key) => ({
    bytes: await desktopApi.getWatermarkPreview(JSON.parse(key) as WatermarkSource),
  }))

  const chooseFiles = async () => {
    try {
      const paths = await desktopApi.selectFiles(t.common.images, RASTER_EXTENSIONS)
      if (paths.length > 0) edit.addFiles(paths)
    } catch (error) {
      setNotice(errorMessage(error, t.failures.chooseFiles))
    }
  }

  useShortcuts({ o: chooseFiles, Enter: edit.save })

  const open = (action: Promise<unknown>) =>
    action.catch((error) => setNotice(errorMessage(error, t.failures.openFile)))

  const picture = preview?.picture
  const isSideways = selected && selected.rotation % 180 !== 0
  const image = picture && (isSideways ? { width: picture.size.height, height: picture.size.width } : picture.size)
  const hasChanges = selected && !isUnchanged(selected)
  const area = selected?.hidden.find(({ id }) => id === areaId)
  const message = notice || selected?.error || (source && mark?.error)

  return (
    <div className="flex h-full min-h-[520px] flex-col">
      <h1 className="page-title mb-5">{t.edit.title}</h1>
      <div className="flex min-h-0 flex-1 gap-5">
        <div className="flex min-h-0 min-w-0 flex-1 flex-col">
          {!selected ? (
            <DropZone
              title={t.common.dropImages}
              subtitle={t.edit.subtitle}
              cards={['JPG', 'WEBP', 'PNG']}
              onChoose={chooseFiles}
            />
          ) : (
            <section aria-label={t.nav.edit} className="card flex min-h-0 flex-1 flex-col overflow-hidden">
              <div className="flex items-center gap-1 border-b border-line px-4 py-2.5">
                <p className="min-w-0 flex-1 truncate font-semibold" title={selected.path}>{fileName(selected.path)}</p>
                {image && (
                  <span className="mr-2 whitespace-nowrap text-xs tabular-nums text-muted">
                    {Math.max(1, Math.round(image.width * selected.crop.width))} ×{' '}
                    {Math.max(1, Math.round(image.height * selected.crop.height))} px
                  </span>
                )}
                <button onClick={edit.rotate} disabled={isBusy} aria-label={t.common.rotate} title={t.common.rotate} className="btn-icon">
                  <ArrowUturnRightIcon className="size-4" />
                </button>
                <button onClick={() => edit.mirror('horizontal')} disabled={isBusy} aria-label={t.edit.mirrorHorizontal} title={t.edit.mirrorHorizontal} className="btn-icon">
                  <ArrowsRightLeftIcon className="size-4" />
                </button>
                <button onClick={() => edit.mirror('vertical')} disabled={isBusy} aria-label={t.edit.mirrorVertical} title={t.edit.mirrorVertical} className="btn-icon">
                  <ArrowsUpDownIcon className="size-4" />
                </button>
                <button onClick={edit.reset} disabled={isBusy || !hasChanges} className="btn px-2 py-1.5 text-muted enabled:hover:text-ink">
                  {t.common.reset}
                </button>
              </div>

              <div className="flex min-h-0 flex-1 flex-col bg-well p-4">
                {picture && image ? (
                  <Stage
                    item={selected}
                    picture={picture.element}
                    image={image}
                    watermark={watermark}
                    mark={source ? (mark?.picture ?? null) : null}
                    isLocked={isBusy}
                    onCrop={edit.setCrop}
                    renderTool={
                      panel === 'hide'
                        ? (shown) => (
                            <HiddenAreas
                              areas={selected.hidden}
                              selectedId={areaId}
                              onSelect={setAreaId}
                              onAdd={(value) => edit.hideArea(value, hideStyle)}
                              onChange={edit.changeArea}
                              onRemove={edit.showArea}
                              shown={shown}
                              image={image}
                              isLocked={isBusy}
                            />
                          )
                        : undefined
                    }
                  />
                ) : (
                  <p className="m-auto text-center text-muted">{preview?.error ?? t.common.opening}</p>
                )}
              </div>
              <Filmstrip onChoose={chooseFiles} />
            </section>
          )}
          {message && <p role="alert" className="mt-3 px-1 text-danger">{message}</p>}
        </div>

        <section aria-label={t.common.options} className="card w-72 shrink-0 self-start p-5">
          <fieldset disabled={isBusy || !selected}>
            <div role="tablist" className="mb-4 flex rounded-xl bg-ink/5 p-1">
              {([['crop', t.edit.crop], ['hide', t.edit.hide], ['watermark', t.edit.watermark]] as const).map(([value, label]) => (
                <button
                  key={value}
                  role="tab"
                  aria-selected={panel === value}
                  onClick={() => {
                    setPanel(value)
                    setAreaId(null)
                  }}
                  className={`flex-auto rounded-lg px-1 py-1.5 text-xs font-semibold transition-colors ${panel === value ? 'bg-surface shadow-sm' : 'text-muted hover:text-ink'}`}
                >
                  {label}
                </button>
              ))}
            </div>

            {panel === 'watermark' ? (
              <WatermarkFields />
            ) : panel === 'hide' ? (
              <HideFields
                style={area?.style ?? hideStyle}
                onStyle={(style) => {
                  setHideStyle(style)
                  if (area) edit.changeArea(area.id, { style })
                }}
                onAdd={() => setAreaId(edit.hideArea(NEW_AREA, hideStyle))}
                onRemove={area && (() => edit.showArea(area.id))}
              />
            ) : (
              <>
                <ChoiceGroup
                  name="crop-ratio"
                  label={t.edit.proportions}
                  choices={(['free', ...RATIOS] as Ratio[]).map((value) => ({ value, label: value === 'free' ? t.edit.free : value }))}
                  value={selected?.ratio ?? 'free'}
                  onChange={(ratio) => image && edit.setRatio(ratio, image)}
                  span={() => 2}
                />
                <p className="mt-3 text-xs text-muted">{t.edit.cropHint}</p>
              </>
            )}
          </fieldset>

          <RunButton
            label={progress ? t.edit.running(progress.current, progress.total) : pending.length > 1 ? t.edit.saveMany(pending.length) : t.edit.save}
            onClick={edit.save}
            disabled={pending.length === 0}
            progress={progress && (progress.current - 1) / progress.total}
          />
          {items.some((item) => item.result) && !isBusy && (
            <button
              onClick={() =>
                open(selected?.result ? desktopApi.openConvertedFile(selected.result.path) : desktopApi.openConversionsFolder())
              }
              className="btn-mint mt-2 w-full"
            >
              <FolderOpenIcon className="size-4" /> {selected?.result ? t.edit.openCopy : t.common.openFolder}
            </button>
          )}
        </section>
      </div>
    </div>
  )
}
