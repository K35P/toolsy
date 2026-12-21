import { LockClosedIcon } from '@heroicons/react/24/outline'
import { useEffect, useRef, useState, type FormEvent } from 'react'
import PasswordField from '@/components/PasswordField'
import { useMessages } from '@/i18n'
import { usePdf } from '@/tools/pdf'
import { fileName } from '@/utils/fileManager'

/** Asks for the password of a protected PDF. */
export default function UnlockDialog({ path }: { path: string }) {
  const t = useMessages()
  const { unlock, skipLocked } = usePdf()
  const dialog = useRef<HTMLDialogElement>(null)
  const [password, setPassword] = useState('')
  const [error, setError] = useState<string | null>(null)
  const [isOpening, setIsOpening] = useState(false)

  useEffect(() => {
    const element = dialog.current
    element?.showModal()
    return () => element?.close()
  }, [])

  const submit = async (event: FormEvent) => {
    event.preventDefault()
    setIsOpening(true)
    setError(await unlock(password))
    setIsOpening(false)
  }

  return (
    <dialog
      ref={dialog}
      aria-labelledby="unlock-title"
      onCancel={(event) => {
        event.preventDefault()
        if (!isOpening) skipLocked()
      }}
      className="m-auto w-96 rounded-card border border-edge bg-[image:var(--page)] p-6 text-ink shadow-card backdrop:bg-black/40"
    >
      <form onSubmit={submit}>
        <LockClosedIcon className="size-6 text-mint-600" />
        <h2 id="unlock-title" className="mt-3 text-lg font-semibold">{t.pdf.unlockTitle}</h2>
        <p className="mb-4 mt-1 break-words text-muted">{fileName(path)}</p>
        <PasswordField label={t.pdf.password} value={password} onChange={setPassword} autoFocus />
        <p role="alert" className="mt-2 min-h-5 text-xs text-danger">{error}</p>
        <div className="mt-3 flex justify-end gap-2">
          <button type="button" onClick={skipLocked} disabled={isOpening} className="btn-soft">
            {t.pdf.skip}
          </button>
          <button disabled={!password || isOpening} className="btn-primary">
            {isOpening ? t.common.opening : t.common.open}
          </button>
        </div>
      </form>
    </dialog>
  )
}
