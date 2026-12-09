import type { Messages } from './en'

const de: Messages = {
  // Header
  language: 'Sprache',

  // Collection bar
  collection: 'Sammlung',
  noCollection: 'Keine Sammlung',
  modified: 'Geändert',
  save: 'Speichern',
  collectionMenu: 'Sammlung verwalten',
  newCollection: 'Neue Sammlung …',
  saveAs: 'Speichern unter …',
  rename: 'Umbenennen …',
  duplicate: 'Duplizieren',
  copyName: '{name} (Kopie)',
  copyNameNumbered: '{name} (Kopie {n})',
  renameTitle: 'Sammlung umbenennen',
  exportFile: 'Exportieren …',
  importFile: 'Importieren …',
  delete: 'Löschen',
  deleteConfirm: '„{name}“ löschen? Das lässt sich nicht rückgängig machen.',
  discardChanges: 'Ungespeicherte Änderungen verwerfen?',
  discard: 'Verwerfen',
  ownSettings: 'eigene Einstellungen',

  // Save dialog
  saveTitle: 'Sammlung speichern',
  name: 'Name',
  nameExists: 'Diesen Namen gibt es schon.',
  withSettings: 'Einstellungen mitspeichern',
  withSettingsHint:
    'Größen, Farbschema und erweiterte Einstellungen gehören dann zur Sammlung. Ohne Haken nutzt sie die aktuelle Vorlage.',
  withSettingsForced:
    'Es ist keine Vorlage gewählt, daher werden die Einstellungen mit der Sammlung gespeichert.',
  unsavedSettingsHint:
    'Deine geänderten Einstellungen werden nicht gespeichert – setze den Haken oder speichere eine Vorlage.',

  // Import conflicts
  importTitle: 'Importieren',
  importConflictPreset: 'Eine Vorlage namens „{name}“ gibt es schon.',
  importConflictCollection: 'Eine Sammlung namens „{name}“ gibt es schon.',
  importLink: 'Mit vorhandener Vorlage verknüpfen',
  importOwn: 'Eigene Einstellungen behalten',
  importReplace: 'Ersetzen',
  importKeepBoth: 'Beide behalten',
  importedNotOpened: 'Die Sammlung „{name}“ wurde importiert, aber nicht geöffnet.',
  importedPresetNotLoaded: 'Die Vorlage „{name}“ wurde importiert, aber nicht geladen.',

  // Main
  urls: 'URLs, eine pro Zeile',
  loadList: 'Liste laden …',
  sizes: 'Größen',
  custom: '+ eigene',
  remove: 'Entfernen',
  removeSize: '{size} entfernen',
  theme: 'Farbschema',
  light: 'Hell',
  dark: 'Dunkel',
  both: 'Beide',

  // Advanced settings
  advanced: 'Erweiterte Einstellungen',
  preset: 'Vorlage',
  saveAsPreset: 'Speichern …',
  presetSaveTitle: 'Vorlage speichern',
  lastPresetHint: 'Die letzte Vorlage lässt sich nicht löschen.',
  presetMenu: 'Vorlage verwalten',
  asNewPreset: 'Als neue Vorlage speichern',
  dpr: 'Pixeldichte',
  wait: 'Extra warten (ms)',
  invalidWait: 'Gib eine ganze Zahl an Millisekunden ein (0 oder mehr).',
  mobile: 'Mobil-Darstellung (Touch) unter 768\u00a0px',
  hide: 'Zusätzlich ausblenden (CSS-Selektoren)',
  cookies: 'Cookies vor dem Laden setzen',
  invalidCookie: 'Kein gültiges Cookie: {cookie} (erwartet name=wert)',
  storage: 'localStorage-Schlüssel für das Farbschema',
  out: 'Zielordner',
  invalidOut: 'Gib den vollständigen Pfad eines Ordners ein, etwa ~/Pictures/Shotix.',
  pick: 'Wählen …',
  checkUpdates: 'Nach Updates suchen',
  alwaysOnTop: 'Fenster immer im Vordergrund',
  subfolder: 'Unterordner pro Durchlauf',
  subfolderHint: 'Zum Beispiel „{example}“',
  browser: 'Browser',
  browserBuiltin: 'Mitgeliefert',
  browserOwn: 'Eigener Browser',
  browserDetected: 'Gefunden: {version}',
  browserInvalid: 'Unter diesem Pfad lässt sich kein Browser starten.',

  // Run
  go: 'Screenshots machen',
  ctrlKey: 'Strg',
  cancel: 'Abbrechen',
  cancelled: 'Abgebrochen',
  busy: 'Es werden bereits Screenshots gemacht.',
  of: 'von',
  home: 'Startseite',
  openFolder: 'Ordner öffnen',
  done: '{ok} von {total} Bild fertig | {ok} von {total} Bildern fertig',
  noUrl: 'Gib mindestens eine URL ein.',
  invalidUrl: 'Keine gültige URL: {url}',
  noSize: 'Wähle mindestens eine Größe.',
  noTheme: 'Wähle ein Farbschema.',
  runFailed: 'Die Screenshots konnten nicht gemacht werden: {error}',
  shotMessage: '{shot}: {message}',

  // First-run browser set-up
  browserTitle: 'Browser wird eingerichtet',
  browserText: 'Einmalig beim ersten Start. Danach geht es ohne Wartezeit.',
  setupError: 'Der Browser konnte nicht eingerichtet werden.',
  retry: 'Erneut versuchen',
  megabytes: '{received} / {total}\u00a0MB',
  megabytesSoFar: '{received}\u00a0MB',

  // Library notices
  readOnlyNotice:
    'Deine Sammlungen und Vorlagen stammen aus einer neueren Shotix-Version. Änderungen werden nicht gespeichert.',
  recoveryFailedNotice:
    'Deine Sammlungen und Vorlagen ließen sich nicht laden: {error}. Änderungen werden nicht gespeichert.',
  recoveredNotice:
    'Deine gespeicherten Sammlungen und Vorlagen waren beschädigt und wurden zurückgesetzt. Die alte Datei liegt jetzt unter {path}.',
  saveFailed: 'Deine Änderungen ließen sich nicht speichern: {error}',

  // Update notice
  updateTitle: 'Version {v} ist da',
  updateText: 'Du nutzt {current}.',
  updateAction: 'Herunterladen',
  dismiss: 'Hinweis schließen',

  // Failed actions
  exportFailed: 'Der Export ist fehlgeschlagen: {error}',
  importFailed: 'Der Import ist fehlgeschlagen: {error}',
  loadListFailed: 'Die Liste ließ sich nicht laden: {error}',
  pickFailed: 'Die Auswahl ist fehlgeschlagen: {error}',
  openFailed: 'Das Öffnen ist fehlgeschlagen: {error}',
  cancelFailed: 'Der Abbruch ist fehlgeschlagen: {error}',
  textFiles: 'Textdateien',

  // App menu (macOS)
  menu: {
    about: 'Über Shotix',
    services: 'Dienste',
    hide: 'Shotix ausblenden',
    hideOthers: 'Andere ausblenden',
    showAll: 'Alle einblenden',
    quit: 'Shotix beenden',
    file: 'Ablage',
    closeWindow: 'Fenster schließen',
    edit: 'Bearbeiten',
    undo: 'Widerrufen',
    redo: 'Wiederholen',
    cut: 'Ausschneiden',
    copy: 'Kopieren',
    paste: 'Einsetzen',
    selectAll: 'Alles auswählen',
    view: 'Darstellung',
    fullscreen: 'Vollbildmodus aktivieren',
    window: 'Fenster',
    minimize: 'Im Dock ablegen',
    zoom: 'Zoomen',
    help: 'Hilfe',
  },

  // Dialogs
  close: 'Schließen',
  confirm: 'Bestätigen',
}

export default de
