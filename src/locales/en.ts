// The English catalogue is the reference: its shape is the `Messages` type the
// other catalogues must match key for key. Message syntax is vue-i18n's:
// `{name}` placeholders, `|` between plural forms.
const en = {
  // Header
  language: 'Language',

  // Collection bar
  collection: 'Collection',
  noCollection: 'No collection',
  modified: 'Modified',
  save: 'Save',
  collectionMenu: 'Manage collection',
  newCollection: 'New collection…',
  saveAs: 'Save as…',
  rename: 'Rename…',
  duplicate: 'Duplicate',
  copyName: '{name} (copy)',
  copyNameNumbered: '{name} (copy {n})',
  renameTitle: 'Rename collection',
  exportFile: 'Export…',
  importFile: 'Import…',
  delete: 'Delete',
  deleteConfirm: 'Delete “{name}”? This cannot be undone.',
  discardChanges: 'Discard unsaved changes?',
  discard: 'Discard',
  ownSettings: 'own settings',

  // Save dialog
  saveTitle: 'Save collection',
  name: 'Name',
  nameExists: 'This name is already taken.',
  withSettings: 'Save settings with it',
  withSettingsHint:
    'Sizes, colour scheme and advanced settings then belong to the collection. Unticked, it uses the current preset.',
  withSettingsForced: 'No preset is selected, so the settings are saved with the collection.',
  unsavedSettingsHint: 'Your setting changes are not saved — tick the box or save a preset.',

  // Import conflicts
  importTitle: 'Import',
  importConflictPreset: 'A preset called “{name}” already exists.',
  importConflictCollection: 'A collection called “{name}” already exists.',
  importLink: 'Link to the existing preset',
  importOwn: 'Keep its own settings',
  importReplace: 'Replace',
  importKeepBoth: 'Keep both',
  importedNotOpened: 'The collection “{name}” was imported but not opened.',
  importedPresetNotLoaded: 'The preset “{name}” was imported but not loaded.',

  // Main
  urls: 'URLs, one per line',
  loadList: 'Load list…',
  sizes: 'Sizes',
  custom: '+ custom',
  remove: 'Remove',
  removeSize: 'Remove {size}',
  theme: 'Colour scheme',
  light: 'Light',
  dark: 'Dark',
  both: 'Both',

  // Advanced settings
  advanced: 'Advanced settings',
  preset: 'Preset',
  saveAsPreset: 'Save…',
  presetSaveTitle: 'Save preset',
  lastPresetHint: 'The last preset cannot be deleted.',
  presetMenu: 'Manage preset',
  asNewPreset: 'Save as a new preset',
  dpr: 'Pixel density',
  wait: 'Extra wait (ms)',
  invalidWait: 'Enter a whole number of milliseconds (0 or more).',
  mobile: 'Mobile rendering (touch) below 768\u00a0px',
  hide: 'Also hide (CSS selectors)',
  cookies: 'Set cookies before loading',
  invalidCookie: 'Not a valid cookie: {cookie} (expected name=value)',
  storage: 'localStorage key for the colour scheme',
  out: 'Output folder',
  invalidOut: 'Enter the full path of a folder, such as ~/Pictures/Shotix.',
  pick: 'Choose…',
  checkUpdates: 'Check for updates',
  alwaysOnTop: 'Keep window on top',
  subfolder: 'Subfolder for each run',
  subfolderHint: 'For example “{example}”',
  browser: 'Browser',
  browserBuiltin: 'Built-in',
  browserOwn: 'Own browser',
  browserDetected: 'Found: {version}',
  browserInvalid: 'No browser could be started from this path.',

  // Run
  go: 'Take screenshots',
  ctrlKey: 'Ctrl',
  cancel: 'Cancel',
  cancelled: 'Cancelled',
  busy: 'Screenshots are already being taken.',
  of: 'of',
  home: 'Home page',
  openFolder: 'Open folder',
  done: '{ok} of {total} image done | {ok} of {total} images done',
  noUrl: 'Enter at least one URL.',
  invalidUrl: 'Not a valid URL: {url}',
  noSize: 'Choose at least one size.',
  noTheme: 'Choose a colour scheme.',
  runFailed: 'The screenshots could not be taken: {error}',
  shotMessage: '{shot}: {message}',

  // First-run browser set-up
  browserTitle: 'Setting up the browser',
  browserText: 'Only on first launch. After that it starts right away.',
  setupError: 'The browser could not be set up.',
  retry: 'Try again',
  megabytes: '{received} / {total}\u00a0MB',
  megabytesSoFar: '{received}\u00a0MB',

  // Library notices
  readOnlyNotice:
    'Your collections and presets come from a newer version of Shotix. Changes will not be saved.',
  recoveryFailedNotice:
    'Your collections and presets could not be loaded: {error}. Changes will not be saved.',
  recoveredNotice:
    'Your saved collections and presets were damaged and have been reset. The old file was kept as {path}.',
  saveFailed: 'Your changes could not be saved: {error}',

  // Update notice
  updateTitle: 'Version {v} is out',
  updateText: 'You are on {current}.',
  updateAction: 'Download',
  dismiss: 'Dismiss notice',

  // Failed actions
  exportFailed: 'The export failed: {error}',
  importFailed: 'The import failed: {error}',
  loadListFailed: 'The list could not be loaded: {error}',
  pickFailed: 'The selection failed: {error}',
  openFailed: 'Opening failed: {error}',
  cancelFailed: 'The run could not be cancelled: {error}',
  textFiles: 'Text files',

  // App menu (macOS), in the words macOS uses
  menu: {
    about: 'About Shotix',
    services: 'Services',
    hide: 'Hide Shotix',
    hideOthers: 'Hide Others',
    showAll: 'Show All',
    quit: 'Quit Shotix',
    file: 'File',
    closeWindow: 'Close Window',
    edit: 'Edit',
    undo: 'Undo',
    redo: 'Redo',
    cut: 'Cut',
    copy: 'Copy',
    paste: 'Paste',
    selectAll: 'Select All',
    view: 'View',
    fullscreen: 'Enter Full Screen',
    window: 'Window',
    minimize: 'Minimize',
    zoom: 'Zoom',
    help: 'Help',
  },

  // Dialogs
  close: 'Close',
  confirm: 'Confirm',
}

export type Messages = typeof en

export default en
