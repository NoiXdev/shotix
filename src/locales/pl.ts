import type { Messages } from './en'

// Counted messages carry three forms (one | few | many), chosen by the Polish
// plural rule in i18n.ts.
const pl: Messages = {
  // Header
  language: 'Język',

  // Collection bar
  collection: 'Kolekcja',
  noCollection: 'Bez kolekcji',
  modified: 'Zmieniona',
  save: 'Zapisz',
  collectionMenu: 'Zarządzaj kolekcją',
  newCollection: 'Nowa kolekcja…',
  saveAs: 'Zapisz jako…',
  rename: 'Zmień nazwę…',
  duplicate: 'Duplikuj',
  copyName: '{name} (kopia)',
  copyNameNumbered: '{name} (kopia {n})',
  renameTitle: 'Zmień nazwę kolekcji',
  exportFile: 'Eksportuj…',
  importFile: 'Importuj…',
  delete: 'Usuń',
  deleteConfirm: 'Usunąć „{name}”? Tej operacji nie można cofnąć.',
  discardChanges: 'Odrzucić niezapisane zmiany?',
  discard: 'Odrzuć',
  ownSettings: 'własne ustawienia',

  // Save dialog
  saveTitle: 'Zapisz kolekcję',
  name: 'Nazwa',
  nameExists: 'Ta nazwa jest już zajęta.',
  withSettings: 'Zapisz też ustawienia',
  withSettingsHint:
    'Rozmiary, schemat kolorów i ustawienia zaawansowane będą wtedy częścią kolekcji. Bez zaznaczenia kolekcja używa bieżącego szablonu.',
  withSettingsForced: 'Nie wybrano szablonu, więc ustawienia zostaną zapisane razem z kolekcją.',
  unsavedSettingsHint: 'Zmiany ustawień nie zostaną zapisane – zaznacz pole lub zapisz szablon.',

  // Import conflicts
  importTitle: 'Import',
  importConflictPreset: 'Szablon o nazwie „{name}” już istnieje.',
  importConflictCollection: 'Kolekcja o nazwie „{name}” już istnieje.',
  importLink: 'Połącz z istniejącym szablonem',
  importOwn: 'Zachowaj własne ustawienia',
  importReplace: 'Zastąp',
  importKeepBoth: 'Zachowaj obie wersje',
  importedNotOpened: 'Kolekcja „{name}” została zaimportowana, ale nie została otwarta.',
  importedPresetNotLoaded: 'Szablon „{name}” został zaimportowany, ale nie został wczytany.',

  // Main
  urls: 'Adresy URL, po jednym w wierszu',
  loadList: 'Wczytaj listę…',
  sizes: 'Rozmiary',
  custom: '+ własny',
  remove: 'Usuń',
  removeSize: 'Usuń {size}',
  theme: 'Schemat kolorów',
  light: 'Jasny',
  dark: 'Ciemny',
  both: 'Oba',

  // Advanced settings
  advanced: 'Ustawienia zaawansowane',
  preset: 'Szablon',
  saveAsPreset: 'Zapisz…',
  presetSaveTitle: 'Zapisz szablon',
  lastPresetHint: 'Musi pozostać co najmniej jeden szablon.',
  presetMenu: 'Zarządzaj szablonem',
  asNewPreset: 'Zapisz jako nowy szablon',
  dpr: 'Gęstość pikseli',
  wait: 'Dodatkowy czas oczekiwania (ms)',
  invalidWait: 'Podaj liczbę całkowitą milisekund (0 lub więcej).',
  mobile: 'Widok mobilny (dotyk) poniżej 768\u00a0px',
  hide: 'Dodatkowo ukryj (selektory CSS)',
  cookies: 'Ustaw pliki cookie przed wczytaniem',
  invalidCookie: 'Nieprawidłowy plik cookie: {cookie} (oczekiwano formatu nazwa=wartość)',
  storage: 'Klucz localStorage dla schematu kolorów',
  out: 'Folder docelowy',
  invalidOut: 'Podaj pełną ścieżkę folderu, np. ~/Pictures/Shotix.',
  pick: 'Wybierz…',
  checkUpdates: 'Sprawdzaj aktualizacje',
  alwaysOnTop: 'Okno zawsze na wierzchu',
  subfolder: 'Podfolder dla każdego uruchomienia',
  subfolderHint: 'Na przykład „{example}”',
  browser: 'Przeglądarka',
  browserBuiltin: 'Wbudowana',
  browserOwn: 'Własna przeglądarka',
  browserDetected: 'Znaleziono: {version}',
  browserInvalid: 'Nie udało się uruchomić przeglądarki z tej ścieżki.',

  // Run
  go: 'Zrób zrzuty ekranu',
  ctrlKey: 'Ctrl',
  cancel: 'Anuluj',
  cancelled: 'Anulowano',
  busy: 'Trwa już wykonywanie zrzutów ekranu.',
  of: 'z',
  home: 'Strona główna',
  openFolder: 'Otwórz folder',
  // Counted by the total: "z 1 zrzutu", but "z 2 zrzutów", "z 5 zrzutów".
  done: 'Gotowe: {ok} z {total} zrzutu | Gotowe: {ok} z {total} zrzutów | Gotowe: {ok} z {total} zrzutów',
  noUrl: 'Podaj co najmniej jeden adres URL.',
  invalidUrl: 'Nieprawidłowy adres URL: {url}',
  noSize: 'Wybierz co najmniej jeden rozmiar.',
  noTheme: 'Wybierz schemat kolorów.',
  runFailed: 'Nie udało się zrobić zrzutów ekranu: {error}',
  shotMessage: '{shot}: {message}',

  // First-run browser set-up
  browserTitle: 'Przygotowywanie przeglądarki',
  browserText: 'Tylko przy pierwszym uruchomieniu. Później aplikacja startuje od razu.',
  setupError: 'Nie udało się przygotować przeglądarki.',
  retry: 'Spróbuj ponownie',
  megabytes: '{received} / {total}\u00a0MB',
  megabytesSoFar: '{received}\u00a0MB',

  // Library notices
  readOnlyNotice:
    'Twoje kolekcje i szablony pochodzą z nowszej wersji aplikacji Shotix. Zmiany nie zostaną zapisane.',
  recoveryFailedNotice:
    'Nie udało się wczytać kolekcji i szablonów: {error}. Zmiany nie zostaną zapisane.',
  recoveredNotice:
    'Zapisane kolekcje i szablony były uszkodzone i zostały zresetowane. Stary plik zachowano jako {path}.',
  saveFailed: 'Nie udało się zapisać zmian: {error}',

  // Update notice
  updateTitle: 'Dostępna jest wersja {v}',
  updateText: 'Używasz wersji {current}.',
  updateAction: 'Pobierz',
  dismiss: 'Zamknij powiadomienie',

  // Failed actions
  exportFailed: 'Eksport nie powiódł się: {error}',
  importFailed: 'Import nie powiódł się: {error}',
  loadListFailed: 'Nie udało się wczytać listy: {error}',
  pickFailed: 'Nie udało się dokonać wyboru: {error}',
  openFailed: 'Nie udało się otworzyć: {error}',
  cancelFailed: 'Nie udało się anulować: {error}',
  textFiles: 'Pliki tekstowe',

  // App menu (macOS)
  menu: {
    about: 'O programie Shotix',
    services: 'Usługi',
    hide: 'Ukryj Shotix',
    hideOthers: 'Ukryj pozostałe',
    showAll: 'Pokaż wszystkie',
    quit: 'Zakończ Shotix',
    file: 'Plik',
    closeWindow: 'Zamknij okno',
    edit: 'Edycja',
    undo: 'Cofnij',
    redo: 'Przywróć',
    cut: 'Wytnij',
    copy: 'Kopiuj',
    paste: 'Wklej',
    selectAll: 'Zaznacz wszystko',
    view: 'Widok',
    fullscreen: 'Włącz tryb pełnoekranowy',
    window: 'Okno',
    minimize: 'Minimalizuj',
    zoom: 'Powiększ',
    help: 'Pomoc',
  },

  // Dialogs
  close: 'Zamknij',
  confirm: 'Potwierdź',
}

export default pl
