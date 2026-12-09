import type { Messages } from './en'

// French typography: a no-break space (\u00a0) before a colon and a narrow
// no-break space (\u202f) before ; ! ? and inside « ».
const fr: Messages = {
  // Header
  language: 'Langue',

  // Collection bar
  collection: 'Collection',
  noCollection: 'Aucune collection',
  modified: 'Modifiée',
  save: 'Enregistrer',
  collectionMenu: 'Gérer la collection',
  newCollection: 'Nouvelle collection…',
  saveAs: 'Enregistrer sous…',
  rename: 'Renommer…',
  duplicate: 'Dupliquer',
  copyName: '{name} (copie)',
  copyNameNumbered: '{name} (copie {n})',
  renameTitle: 'Renommer la collection',
  exportFile: 'Exporter…',
  importFile: 'Importer…',
  delete: 'Supprimer',
  deleteConfirm: 'Supprimer «\u202f{name}\u202f»\u202f? Cette action est irréversible.',
  discardChanges: 'Abandonner les modifications non enregistrées\u202f?',
  discard: 'Abandonner',
  ownSettings: 'réglages personnalisés',

  // Save dialog
  saveTitle: 'Enregistrer la collection',
  name: 'Nom',
  nameExists: 'Ce nom est déjà utilisé.',
  withSettings: 'Enregistrer aussi les réglages',
  withSettingsHint:
    'Les tailles, le thème et les réglages avancés sont alors enregistrés avec la collection. Sinon, elle utilise le préréglage actuel.',
  withSettingsForced:
    'Aucun préréglage n’est sélectionné, les réglages sont donc enregistrés avec la collection.',
  unsavedSettingsHint:
    'Vos modifications de réglages ne sont pas enregistrées — cochez la case ou enregistrez un préréglage.',

  // Import conflicts
  importTitle: 'Importer',
  importConflictPreset: 'Un préréglage nommé «\u202f{name}\u202f» existe déjà.',
  importConflictCollection: 'Une collection nommée «\u202f{name}\u202f» existe déjà.',
  importLink: 'Lier au préréglage existant',
  importOwn: 'Garder ses propres réglages',
  importReplace: 'Remplacer',
  importKeepBoth: 'Garder les deux',
  importedNotOpened: 'La collection «\u202f{name}\u202f» a été importée mais pas ouverte.',
  importedPresetNotLoaded: 'Le préréglage «\u202f{name}\u202f» a été importé mais pas chargé.',

  // Main
  urls: 'URL, une par ligne',
  loadList: 'Charger une liste…',
  sizes: 'Tailles',
  custom: '+ personnalisée',
  remove: 'Retirer',
  removeSize: 'Retirer {size}',
  theme: 'Thème de couleurs',
  light: 'Clair',
  dark: 'Sombre',
  both: 'Les deux',

  // Advanced settings
  advanced: 'Réglages avancés',
  preset: 'Préréglage',
  saveAsPreset: 'Enregistrer…',
  presetSaveTitle: 'Enregistrer le préréglage',
  lastPresetHint: 'Le seul préréglage restant ne peut pas être supprimé.',
  presetMenu: 'Gérer le préréglage',
  asNewPreset: 'Enregistrer comme nouveau préréglage',
  dpr: 'Densité de pixels',
  wait: 'Attente supplémentaire (ms)',
  invalidWait: 'Saisissez un nombre entier de millisecondes (0 ou plus).',
  mobile: 'Affichage mobile (tactile) en dessous de 768\u00a0px',
  hide: 'Masquer également (sélecteurs CSS)',
  cookies: 'Définir des cookies avant le chargement',
  invalidCookie: 'Cookie non valide\u00a0: {cookie} (format attendu nom=valeur)',
  storage: 'Clé localStorage pour le thème',
  out: 'Dossier de destination',
  invalidOut: 'Saisissez le chemin complet d’un dossier, par exemple ~/Pictures/Shotix.',
  pick: 'Choisir…',
  checkUpdates: 'Rechercher automatiquement les mises à jour',
  alwaysOnTop: 'Garder la fenêtre au premier plan',
  subfolder: 'Sous-dossier pour chaque exécution',
  subfolderHint: 'Par exemple « {example} »',
  browser: 'Navigateur',
  browserBuiltin: 'Intégré',
  browserOwn: 'Votre navigateur',
  browserDetected: 'Détecté\u00a0: {version}',
  browserInvalid: 'Impossible de lancer un navigateur depuis ce chemin.',

  // Run
  go: 'Lancer les captures',
  ctrlKey: 'Ctrl',
  cancel: 'Annuler',
  cancelled: 'Annulé',
  busy: 'Des captures sont déjà en cours.',
  of: 'sur',
  home: 'Page d’accueil',
  openFolder: 'Ouvrir le dossier',
  done: 'Captures terminées\u00a0: {ok} sur {total}',
  noUrl: 'Saisissez au moins une URL.',
  invalidUrl: 'URL non valide\u00a0: {url}',
  noSize: 'Choisissez au moins une taille.',
  noTheme: 'Choisissez un thème de couleurs.',
  runFailed: 'Impossible de faire les captures\u00a0: {error}',
  shotMessage: '{shot}\u00a0: {message}',

  // First-run browser set-up
  browserTitle: 'Installation du navigateur',
  browserText: 'Uniquement au premier lancement. Ensuite, tout démarre immédiatement.',
  setupError: 'Impossible d’installer le navigateur.',
  retry: 'Réessayer',
  megabytes: '{received} / {total}\u00a0Mo',
  megabytesSoFar: '{received}\u00a0Mo',

  // Library notices
  readOnlyNotice:
    'Vos collections et préréglages proviennent d’une version plus récente de Shotix. Les modifications ne seront pas enregistrées.',
  recoveryFailedNotice:
    'Impossible de charger vos collections et préréglages\u00a0: {error}. Les modifications ne seront pas enregistrées.',
  recoveredNotice:
    'Vos collections et préréglages enregistrés étaient endommagés et ont été réinitialisés. L’ancien fichier a été conservé sous {path}.',
  saveFailed: 'Impossible d’enregistrer vos modifications\u00a0: {error}',

  // Update notice
  updateTitle: 'La version {v} est disponible',
  updateText: 'Vous utilisez la version {current}.',
  updateAction: 'Télécharger',
  dismiss: 'Fermer la notification',

  // Failed actions
  exportFailed: 'L’exportation a échoué\u00a0: {error}',
  importFailed: 'L’importation a échoué\u00a0: {error}',
  loadListFailed: 'Impossible de charger la liste\u00a0: {error}',
  pickFailed: 'La sélection a échoué\u00a0: {error}',
  openFailed: 'Impossible d’ouvrir\u00a0: {error}',
  cancelFailed: 'Impossible d’annuler\u00a0: {error}',
  textFiles: 'Fichiers texte',

  // App menu (macOS)
  menu: {
    about: 'À propos de Shotix',
    services: 'Services',
    hide: 'Masquer Shotix',
    hideOthers: 'Masquer les autres',
    showAll: 'Tout afficher',
    quit: 'Quitter Shotix',
    file: 'Fichier',
    closeWindow: 'Fermer la fenêtre',
    edit: 'Édition',
    undo: 'Annuler',
    redo: 'Rétablir',
    cut: 'Couper',
    copy: 'Copier',
    paste: 'Coller',
    selectAll: 'Tout sélectionner',
    view: 'Présentation',
    fullscreen: 'Passer en mode plein écran',
    window: 'Fenêtre',
    minimize: 'Placer dans le Dock',
    zoom: 'Réduire/agrandir',
    help: 'Aide',
  },

  // Dialogs
  close: 'Fermer',
  confirm: 'Confirmer',
}

export default fr
