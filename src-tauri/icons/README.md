# Icone Tauri

La configurazione Tauri usa gli asset in `../build/`: `icon.png` (Linux), `icon.ico` (Windows) e `icon.icns` (macOS). Non modificarli a mano: si generano dai sorgenti vettoriali.

- `build/icon.svg`: a tutta area, per Windows, Linux e `public/favicon.ico`
- `build/icon-macos.svg`: stesso disegno con il margine previsto da macOS

```sh
pnpm tauri icon build/icon.svg -o /tmp/toolsy-icon
cp /tmp/toolsy-icon/icon.png /tmp/toolsy-icon/icon.ico build/
cp /tmp/toolsy-icon/icon.ico public/favicon.ico

pnpm tauri icon build/icon-macos.svg -o /tmp/toolsy-icon-macos
cp /tmp/toolsy-icon-macos/icon.icns build/
```

Il marchio dentro l'app è in `src/components/Logo.tsx`: se cambia la forma, aggiornarlo insieme alle icone.
