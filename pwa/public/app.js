import { decryptText, encryptText } from "./js/crypto.js";
import {
  createNewNote,
  formatNoteDate,
  noteBody,
  notePreview,
  noteRawTitle,
  noteTitle,
  nowSeconds,
  parseNotes,
  serializeNotes,
  setNoteParts,
  sortNotes,
} from "./js/notes.js";
import { ApiError, NotesApi } from "./js/api.js";

const STORAGE_KEYS = {
  pin: "classic-notes.pwa.pin",
  key: "classic-notes.pwa.encryptionKey",
  device: "classic-notes.pwa.device",
};

const SYNC_DEBOUNCE_MS = 1200;
const HEARTBEAT_MS = 60_000;

const $ = (id) => document.getElementById(id);

const dom = {
  authScreen: $("auth-screen"),
  authForm: $("auth-form"),
  authSubtitle: $("auth-subtitle"),
  authError: $("auth-error"),
  authSubmit: $("auth-submit"),
  pinInput: $("pin-input"),
  keyInput: $("key-input"),
  btnForget: $("btn-forget"),

  appScreen: $("app-screen"),
  syncStatus: $("sync-status"),
  syncText: $("sync-text"),
  btnSync: $("btn-sync"),
  btnLogout: $("btn-logout"),

  listView: $("list-view"),
  searchInput: $("search-input"),
  btnClearSearch: $("btn-clear-search"),
  notesCount: $("notes-count"),
  btnOpenTrash: $("btn-open-trash"),
  trashCount: $("trash-count"),
  notesList: $("notes-list"),
  listEmpty: $("list-empty"),

  trashView: $("trash-view"),
  btnTrashBack: $("btn-trash-back"),
  btnEmptyTrash: $("btn-empty-trash"),
  trashList: $("trash-list"),
  trashEmpty: $("trash-empty"),

  editorView: $("editor-view"),
  btnEditorBack: $("btn-editor-back"),
  btnPinNote: $("btn-pin-note"),
  btnTrashNote: $("btn-trash-note"),
  noteTitle: $("note-title"),
  noteBody: $("note-body"),

  fabNew: $("fab-new"),
  toast: $("toast"),

  confirmModal: $("confirm-modal"),
  confirmBackdrop: $("confirm-backdrop"),
  confirmTitle: $("confirm-title"),
  confirmMessage: $("confirm-message"),
  confirmCancel: $("confirm-cancel"),
  confirmAccept: $("confirm-accept"),
};

const state = {
  api: null,
  pin: "",
  encryptionKey: "",
  device: "",
  notes: [],
  view: "list",
  selectedId: null,
  search: "",
  editorDirty: false,
  dirty: false,
  revision: 0,
  syncing: false,
  syncQueued: false,
  unlocked: false,
  authBusy: false,
  lastSyncAt: null,
  heartbeatTimer: null,
  syncTimer: null,
  toastTimer: null,
  modalResolve: null,
};

/* ---------- Utilidades ---------- */

function storageGet(key) {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function storageSet(key, value) {
  try {
    localStorage.setItem(key, value);
    return true;
  } catch {
    return false;
  }
}

function storageRemove(key) {
  try {
    localStorage.removeItem(key);
  } catch {
    // localStorage puede no estar disponible en modo privado restringido.
  }
}

function loadCredentials() {
  return {
    pin: storageGet(STORAGE_KEYS.pin) || "",
    key: storageGet(STORAGE_KEYS.key) || "",
  };
}

function saveCredentials(pin, key) {
  const savedPin = storageSet(STORAGE_KEYS.pin, pin);
  const savedKey = storageSet(STORAGE_KEYS.key, key);
  return savedPin && savedKey;
}

function clearCredentials() {
  storageRemove(STORAGE_KEYS.pin);
  storageRemove(STORAGE_KEYS.key);
}

function getOrCreateDeviceName() {
  const stored = storageGet(STORAGE_KEYS.device);
  if (stored) return stored;

  let platform =
    (navigator.userAgentData && navigator.userAgentData.platform) ||
    navigator.platform ||
    "Web";
  const userAgent = navigator.userAgent || "";
  if (
    /iPhone|iPad|iPod/i.test(userAgent) ||
    (platform === "MacIntel" && navigator.maxTouchPoints > 1)
  ) {
    platform = "iOS";
  }

  const safePlatform =
    String(platform)
      .replace(/\s+/g, "-")
      .replace(/[^\w.-]/g, "")
      .slice(0, 40) || "Web";
  const deviceName = `PWA-${safePlatform}`;
  storageSet(STORAGE_KEYS.device, deviceName);
  return deviceName;
}

function setHidden(element, hidden) {
  element.hidden = Boolean(hidden);
}

function setSyncStatus(kind, text) {
  dom.syncStatus.dataset.state = kind;
  dom.syncText.textContent = text;
}

function formatClock(timestamp) {
  const date = new Date(timestamp);
  const pad = (value) => String(value).padStart(2, "0");
  return `${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`;
}

function lastSyncLabel() {
  return state.lastSyncAt ? `Guardado ${formatClock(state.lastSyncAt)}` : "Sincronizado";
}

function showToast(message, kind = "info") {
  if (!message) return;
  window.clearTimeout(state.toastTimer);
  dom.toast.textContent = message;
  dom.toast.dataset.kind = kind;
  dom.toast.hidden = false;
  state.toastTimer = window.setTimeout(() => {
    dom.toast.hidden = true;
  }, 3400);
}

function describeError(error) {
  if (error instanceof ApiError) {
    if (error.status === 0) {
      return navigator.onLine === false
        ? "Sin conexión"
        : "No se pudo conectar con el servidor";
    }
    if (error.status === 401) return "PIN incorrecto";
    return error.message || "Error de sincronización";
  }
  return error && error.message ? error.message : "Error de sincronización";
}

/* ---------- Modal de confirmación ---------- */

function closeConfirm(result) {
  dom.confirmModal.hidden = true;
  const resolve = state.modalResolve;
  state.modalResolve = null;
  if (resolve) resolve(result);
}

function confirmDialog(
  message,
  {
    title = "Confirmar",
    confirmLabel = "Confirmar",
    cancelLabel = "Cancelar",
    danger = false,
  } = {},
) {
  if (state.modalResolve) closeConfirm(false);
  dom.confirmTitle.textContent = title;
  dom.confirmMessage.textContent = message;
  dom.confirmAccept.textContent = confirmLabel;
  dom.confirmCancel.textContent = cancelLabel;
  dom.confirmAccept.className = danger ? "danger-button" : "primary-button";
  dom.confirmModal.hidden = false;
  return new Promise((resolve) => {
    state.modalResolve = resolve;
    (danger ? dom.confirmCancel : dom.confirmAccept).focus();
  });
}

dom.confirmAccept.addEventListener("click", () => closeConfirm(true));
dom.confirmCancel.addEventListener("click", () => closeConfirm(false));
dom.confirmBackdrop.addEventListener("click", () => closeConfirm(false));
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape" && !dom.confirmModal.hidden) {
    event.preventDefault();
    closeConfirm(false);
  }
});

/* ---------- Autenticación ---------- */

function setAuthError(message) {
  if (!message) {
    dom.authError.textContent = "";
    dom.authError.hidden = true;
    return;
  }
  dom.authError.textContent = message;
  dom.authError.hidden = false;
}

function updateAuthChrome() {
  const stored = loadCredentials();
  const hasSaved = Boolean(stored.pin && stored.key);
  const hasAny = Boolean(stored.pin || stored.key);
  dom.authSubtitle.textContent = hasSaved
    ? "Introduce tu PIN y clave para desbloquear"
    : "Configura tu acceso";
  dom.authSubmit.textContent = hasSaved ? "Desbloquear" : "Guardar y entrar";
  dom.btnForget.hidden = !hasAny;
}

function setAuthLoading(loading) {
  state.authBusy = loading;
  dom.pinInput.disabled = loading;
  dom.keyInput.disabled = loading;
  dom.authSubmit.disabled = loading;
  dom.btnForget.disabled = loading;
  if (loading) {
    dom.authSubtitle.textContent = "Conectando con Cloudflare R2…";
    dom.authSubmit.textContent = "Conectando…";
  } else {
    updateAuthChrome();
  }
}

function showAuthScreen() {
  setHidden(dom.appScreen, true);
  setHidden(dom.authScreen, false);
}

function handleForgetCredentials() {
  if (state.authBusy) return;
  clearCredentials();
  dom.pinInput.value = "";
  dom.keyInput.value = "";
  setAuthError("");
  updateAuthChrome();
}

async function unlock(pin, encryptionKey) {
  if (state.authBusy) return false;
  setAuthError("");
  setAuthLoading(true);

  const api = new NotesApi(pin);
  const device = getOrCreateDeviceName();
  let acquired = false;

  try {
    try {
      await api.acquireLock(device, nowSeconds(), false);
      acquired = true;
    } catch (error) {
      if (
        error instanceof ApiError &&
        error.status === 409 &&
        error.payload &&
        error.payload.lock
      ) {
        const lock = error.payload.lock;
        const force = await confirmDialog(
          `Sesión activa en «${lock.device}». ¿Forzar el bloqueo para continuar?`,
          {
            title: "Sesión activa",
            confirmLabel: "Forzar bloqueo",
            cancelLabel: "Cancelar",
            danger: true,
          },
        );
        if (!force) {
          throw new ApiError("Sesión activa en otro dispositivo.", {
            status: 409,
            code: "LOCKED",
            payload: error.payload,
          });
        }
        await api.acquireLock(device, nowSeconds(), true);
        acquired = true;
      } else {
        throw error;
      }
    }

    const encrypted = await api.downloadNotes();
    const created = encrypted === null;
    let raw = "";
    if (!created) {
      try {
        raw = await decryptText(encrypted, encryptionKey);
      } catch (error) {
        throw new Error(error && error.message ? error.message : "No se pudieron descifrar las notas.");
      }
    }

    const notes = parseNotes(raw);
    sortNotes(notes);

    state.api = api;
    state.pin = pin;
    state.encryptionKey = encryptionKey;
    state.device = device;
    state.notes = notes;
    state.view = "list";
    state.selectedId = null;
    state.search = "";
    state.editorDirty = false;
    state.dirty = created;
    state.revision = created ? 1 : 0;
    state.syncing = false;
    state.syncQueued = false;
    state.unlocked = true;
    state.lastSyncAt = created ? null : Date.now();
    acquired = false;

    const saved = saveCredentials(pin, encryptionKey);

    dom.pinInput.value = "";
    dom.keyInput.value = "";
    dom.searchInput.value = "";
    dom.noteTitle.value = "";
    dom.noteBody.value = "";
    setAuthError("");

    showAppScreen();
    setSyncing(false);
    render();
    startHeartbeat();

    if (created) {
      setSyncStatus("saving", "Sincronizando…");
      syncNow({ force: true });
    } else {
      setSyncStatus("synced", lastSyncLabel());
    }

    if (!saved) {
      showToast("No se pudieron guardar las credenciales en este dispositivo.", "error");
    }
    return true;
  } catch (error) {
    if (acquired) {
      try {
        await api.releaseLock();
      } catch {
        // El lock caduca solo a los 180 s si no se puede borrar.
      }
    }

    let message;
    if (error instanceof ApiError) {
      if (error.status === 401) {
        message = "PIN incorrecto. Revisa APP_PIN en Cloudflare Pages.";
      } else if (error.status === 0) {
        message = "Sin conexión con el servidor. Comprueba tu red e inténtalo de nuevo.";
      } else {
        message = error.message;
      }
    } else {
      message = error && error.message ? error.message : "No se pudo desbloquear.";
    }
    setAuthError(message);
    showAuthScreen();
    return false;
  } finally {
    setAuthLoading(false);
  }
}

function showAppScreen() {
  setHidden(dom.authScreen, true);
  setHidden(dom.appScreen, false);
}

async function handleAuthSubmit(event) {
  event.preventDefault();
  if (state.authBusy) return;
  const pin = dom.pinInput.value;
  const encryptionKey = dom.keyInput.value;
  if (!pin) {
    setAuthError("Introduce el PIN de acceso.");
    return;
  }
  if (!encryptionKey) {
    setAuthError("Introduce la clave de cifrado de tus notas.");
    return;
  }
  await unlock(pin, encryptionKey);
}

/* ---------- Sincronización ---------- */

function clearSyncTimer() {
  if (state.syncTimer !== null) {
    window.clearTimeout(state.syncTimer);
    state.syncTimer = null;
  }
}

function scheduleSync(delay = SYNC_DEBOUNCE_MS) {
  clearSyncTimer();
  state.syncTimer = window.setTimeout(() => {
    state.syncTimer = null;
    syncNow({ force: false });
  }, delay);
}

function setSyncing(isSyncing) {
  state.syncing = isSyncing;
  dom.btnSync.classList.toggle("is-spinning", isSyncing);
  dom.btnSync.disabled = isSyncing;
  dom.btnLogout.disabled = isSyncing;
}

function markDirty({ sync = true } = {}) {
  state.dirty = true;
  state.revision += 1;
  setSyncStatus("pending", "Cambios sin guardar");
  if (sync) scheduleSync(SYNC_DEBOUNCE_MS);
}

async function syncNow({ force = false, notify = false } = {}) {
  if (!state.unlocked || !state.api) return false;
  if (state.syncing) {
    state.syncQueued = true;
    return false;
  }
  if (!state.dirty && !force) return true;

  clearSyncTimer();
  const revision = state.revision;
  setSyncing(true);
  setSyncStatus("saving", "Sincronizando…");

  try {
    const raw = serializeNotes(state.notes);
    const encrypted = await encryptText(raw, state.encryptionKey);

    // Igual que SaveAndSync en Rust: renovar lock.json antes de subir.
    await state.api.acquireLock(state.device, nowSeconds(), true);
    await state.api.uploadNotes(encrypted);

    state.lastSyncAt = Date.now();

    if (state.revision === revision) {
      state.dirty = false;
      setSyncStatus("synced", lastSyncLabel());
    } else {
      state.dirty = true;
      state.syncQueued = true;
      setSyncStatus("pending", "Cambios sin guardar");
    }
    return true;
  } catch (error) {
    state.dirty = true;
    const message = describeError(error);
    setSyncStatus("error", message);
    if (notify) showToast(message, "error");
    return false;
  } finally {
    setSyncing(false);
    if (state.syncQueued) {
      state.syncQueued = false;
      if (state.unlocked && state.dirty) scheduleSync(150);
    }
  }
}

async function manualSync() {
  if (!state.unlocked || state.syncing) {
    if (state.syncing) state.syncQueued = true;
    return;
  }

  flushEditor();

  if (state.dirty) {
    const ok = await syncNow({ force: true, notify: true });
    if (ok) showToast("Notas sincronizadas");
    return;
  }

  clearSyncTimer();
  const revisionAtStart = state.revision;
  setSyncing(true);
  setSyncStatus("saving", "Sincronizando…");
  let needPush = false;

  try {
    await state.api.acquireLock(state.device, nowSeconds(), true);
    const encrypted = await state.api.downloadNotes();

    // Si el usuario editó mientras se descargaba, no pisar sus cambios:
    // se conserva lo local y se encola una subida.
    if (state.revision !== revisionAtStart || state.dirty) {
      setSyncStatus("pending", "Cambios sin guardar");
      state.syncQueued = true;
      return;
    }

    if (encrypted === null) {
      state.notes = sortNotes(parseNotes(""));
      state.dirty = true;
      state.revision += 1;
      needPush = true;
      if (state.view === "editor") {
        state.view = "list";
        state.selectedId = null;
        state.editorDirty = false;
      }
      render();
    } else {
      const raw = await decryptText(encrypted, state.encryptionKey);
      if (state.revision !== revisionAtStart || state.dirty) {
        setSyncStatus("pending", "Cambios sin guardar");
        state.syncQueued = true;
        return;
      }
      const incoming = parseNotes(raw);
      sortNotes(incoming);
      const before = serializeNotes(state.notes);
      const after = serializeNotes(incoming);

      state.notes = incoming;
      state.dirty = false;
      state.lastSyncAt = Date.now();

      if (state.view === "editor") {
        const selected = noteById(state.selectedId);
        if (selected && !selected.deleted) {
          populateEditor(selected);
        } else {
          state.view = "list";
          state.selectedId = null;
          state.editorDirty = false;
        }
      }
      render();
      setSyncStatus("synced", lastSyncLabel());
      showToast(before === after ? "Todo está sincronizado" : "Notas actualizadas desde R2");
    }
  } catch (error) {
    const message = describeError(error);
    setSyncStatus("error", message);
    showToast(message, "error");
  } finally {
    setSyncing(false);
    if (needPush) {
      await syncNow({ force: true, notify: true });
    } else if (state.syncQueued) {
      state.syncQueued = false;
      if (state.dirty) scheduleSync(150);
    }
  }
}

function startHeartbeat() {
  stopHeartbeat();
  state.heartbeatTimer = window.setInterval(async () => {
    if (!state.unlocked || !state.api) return;
    try {
      await state.api.acquireLock(state.device, nowSeconds(), true);
    } catch (error) {
      if (error instanceof ApiError && error.status === 401) {
        setSyncStatus("error", "PIN incorrecto");
      } else if (error instanceof ApiError && error.status === 0 && !state.dirty) {
        setSyncStatus("error", "Sin conexión");
      }
    }
  }, HEARTBEAT_MS);
}

function stopHeartbeat() {
  if (state.heartbeatTimer !== null) {
    window.clearInterval(state.heartbeatTimer);
    state.heartbeatTimer = null;
  }
}

async function releaseLockKeepalive() {
  if (!state.unlocked || !state.api) return;
  try {
    await state.api.releaseLock({ keepalive: true });
  } catch {
    // El lock caduca solo.
  }
}

async function logout() {
  if (!state.unlocked || state.syncing) return;

  flushEditor();

  if (state.dirty) {
    const saved = await syncNow({ force: true });
    if (!saved) {
      const discard = await confirmDialog(
        "Hay cambios que no se han podido sincronizar. ¿Cerrar sesión y descartarlos?",
        {
          title: "Cambios sin sincronizar",
          confirmLabel: "Descartar y salir",
          cancelLabel: "Seguir editando",
          danger: true,
        },
      );
      if (!discard) return;
    }
  }

  stopHeartbeat();
  clearSyncTimer();

  if (state.api) {
    try {
      await state.api.releaseLock();
    } catch {
      // Si no hay red, el lock caduca solo a los 180 s.
    }
  }

  clearCredentials();

  state.api = null;
  state.pin = "";
  state.encryptionKey = "";
  state.notes = [];
  state.view = "list";
  state.selectedId = null;
  state.search = "";
  state.editorDirty = false;
  state.dirty = false;
  state.revision = 0;
  state.syncQueued = false;
  state.unlocked = false;
  state.lastSyncAt = null;

  dom.searchInput.value = "";
  dom.noteTitle.value = "";
  dom.noteBody.value = "";
  dom.pinInput.value = "";
  dom.keyInput.value = "";
  setAuthError("");
  setSyncStatus("idle", "");
  showAuthScreen();
  setAuthLoading(false);
}

/* ---------- Notas y vistas ---------- */

function noteById(id) {
  return state.notes.find((note) => note.id === id) || null;
}

function activeNoteCount() {
  return state.notes.reduce((count, note) => count + (note.deleted ? 0 : 1), 0);
}

function trashNoteCount() {
  return state.notes.reduce((count, note) => count + (note.deleted ? 1 : 0), 0);
}

function populateEditor(note) {
  dom.noteTitle.value = noteRawTitle(note);
  dom.noteBody.value = noteBody(note);
  state.editorDirty = false;
}

function commitEditor() {
  const note = noteById(state.selectedId);
  if (!note || note.deleted) return false;
  const previous = note.content;
  setNoteParts(note, dom.noteTitle.value, dom.noteBody.value);
  if (note.content === previous) return false;
  note.updated = nowSeconds();
  return true;
}

function flushEditor() {
  if (state.view !== "editor" || !state.selectedId || !state.editorDirty) {
    return false;
  }
  state.editorDirty = false;
  const changed = commitEditor();
  if (changed) markDirty();
  return changed;
}

function handleEditorInput() {
  state.editorDirty = true;
  if (commitEditor()) {
    markDirty();
  }
}

function updateEditorToolbar() {
  const note = noteById(state.selectedId);
  if (!note || note.deleted) {
    dom.btnPinNote.disabled = true;
    dom.btnTrashNote.disabled = true;
    return;
  }
  dom.btnPinNote.disabled = false;
  dom.btnPinNote.setAttribute("aria-pressed", note.pinned ? "true" : "false");
  dom.btnPinNote.textContent = note.pinned ? "Fijada" : "Fijar";

  const isLastActive = activeNoteCount() <= 1;
  dom.btnTrashNote.disabled = isLastActive;
  dom.btnTrashNote.title = isLastActive
    ? "No puedes enviar la última nota a la papelera"
    : "Mover a la papelera";
}

function buildNoteText(note) {
  const fragment = document.createDocumentFragment();

  const titleRow = document.createElement("div");
  titleRow.className = "note-card-title-row";

  const title = document.createElement("span");
  title.className = "note-card-title";
  title.textContent = noteTitle(note);
  titleRow.append(title);

  if (note.pinned) {
    const pin = document.createElement("span");
    pin.className = "note-pin";
    pin.textContent = "Fijada";
    titleRow.append(pin);
  }

  const preview = document.createElement("p");
  preview.className = "note-preview";
  const previewText = notePreview(note);
  if (previewText) {
    preview.textContent = previewText;
  } else {
    preview.textContent = "Nota vacía";
    preview.classList.add("is-empty");
  }

  const meta = document.createElement("div");
  meta.className = "note-meta";
  meta.textContent = formatNoteDate(note.updated);

  fragment.append(titleRow, preview, meta);
  return fragment;
}

function createNoteCard(note) {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "note-card";
  button.dataset.id = String(note.id);
  button.append(buildNoteText(note));
  button.addEventListener("click", () => openEditor(note.id));
  return button;
}

function createTrashItem(note) {
  const article = document.createElement("article");
  article.className = "trash-item";

  const content = document.createElement("div");
  content.className = "trash-item-content";
  content.append(buildNoteText(note));

  const actions = document.createElement("div");
  actions.className = "trash-item-actions";

  const restoreButton = document.createElement("button");
  restoreButton.type = "button";
  restoreButton.className = "small-button";
  restoreButton.textContent = "Restaurar";
  restoreButton.addEventListener("click", () => restoreNote(note.id));

  const deleteButton = document.createElement("button");
  deleteButton.type = "button";
  deleteButton.className = "small-button danger";
  deleteButton.textContent = "Eliminar";
  deleteButton.addEventListener("click", () => deleteForever(note.id));

  actions.append(restoreButton, deleteButton);
  article.append(content, actions);
  return article;
}

function renderList() {
  const active = state.notes.filter((note) => !note.deleted);
  const query = state.search.toLowerCase();
  const filtered = query
    ? active.filter((note) => String(note.content || "").toLowerCase().includes(query))
    : active;

  const scrollTop = dom.notesList.scrollTop;
  dom.notesList.replaceChildren();
  const fragment = document.createDocumentFragment();
  for (const note of filtered) fragment.append(createNoteCard(note));
  dom.notesList.append(fragment);
  dom.notesList.scrollTop = scrollTop;

  dom.notesCount.textContent = `${active.length} ${active.length === 1 ? "nota" : "notas"}`;
  dom.trashCount.textContent = String(trashNoteCount());
  dom.btnClearSearch.hidden = state.search.length === 0;
  dom.listEmpty.hidden = filtered.length !== 0;
  dom.notesList.hidden = filtered.length === 0;
}

function renderTrash() {
  const trash = state.notes.filter((note) => note.deleted);
  const scrollTop = dom.trashList.scrollTop;
  dom.trashList.replaceChildren();
  const fragment = document.createDocumentFragment();
  for (const note of trash) fragment.append(createTrashItem(note));
  dom.trashList.append(fragment);
  dom.trashList.scrollTop = scrollTop;

  dom.trashEmpty.hidden = trash.length !== 0;
  dom.trashList.hidden = trash.length === 0;
  dom.btnEmptyTrash.disabled = trash.length === 0;
}

function render() {
  setHidden(dom.listView, state.view !== "list");
  setHidden(dom.trashView, state.view !== "trash");
  setHidden(dom.editorView, state.view !== "editor");
  setHidden(dom.fabNew, state.view !== "list");

  if (state.view === "list") {
    renderList();
  } else if (state.view === "trash") {
    renderTrash();
  } else {
    updateEditorToolbar();
  }
}

function openEditor(id) {
  flushEditor();
  const note = noteById(id);
  if (!note || note.deleted) return;
  state.selectedId = id;
  state.view = "editor";
  populateEditor(note);
  render();
}

function backFromEditor() {
  flushEditor();
  state.view = "list";
  state.selectedId = null;
  state.editorDirty = false;
  render();
}

function createNote() {
  flushEditor();
  const note = createNewNote(state.notes);
  state.selectedId = note.id;
  state.view = "editor";
  populateEditor(note);
  markDirty();
  render();
  window.requestAnimationFrame(() => dom.noteTitle.focus());
}

function togglePin() {
  flushEditor();
  const note = noteById(state.selectedId);
  if (!note || note.deleted) return;
  note.pinned = !note.pinned;
  note.updated = nowSeconds();
  sortNotes(state.notes);
  markDirty();
  render();
  showToast(note.pinned ? "Nota fijada" : "Nota desfijada");
}

function trashSelected() {
  flushEditor();
  const note = noteById(state.selectedId);
  if (!note || note.deleted) return;
  if (activeNoteCount() <= 1) {
    showToast("No puedes enviar la última nota a la papelera.", "error");
    return;
  }
  note.deleted = true;
  markDirty();
  state.view = "list";
  state.selectedId = null;
  state.editorDirty = false;
  render();
  showToast("Nota movida a la papelera");
}

function openTrash() {
  flushEditor();
  state.view = "trash";
  state.selectedId = null;
  state.editorDirty = false;
  render();
}

function backFromTrash() {
  state.view = "list";
  render();
}

function restoreNote(id) {
  const note = noteById(id);
  if (!note || !note.deleted) return;
  note.deleted = false;
  note.updated = nowSeconds();
  sortNotes(state.notes);
  markDirty();
  if (trashNoteCount() === 0) {
    state.view = "list";
  }
  render();
  showToast("Nota restaurada");
}

async function deleteForever(id) {
  const note = noteById(id);
  if (!note || !note.deleted) return;
  const confirmed = await confirmDialog(
    `¿Eliminar «${noteTitle(note)}» definitivamente? No se podrá recuperar.`,
    {
      title: "Eliminar nota",
      confirmLabel: "Eliminar",
      cancelLabel: "Cancelar",
      danger: true,
    },
  );
  if (!confirmed) return;

  const index = state.notes.findIndex((item) => item.id === id);
  if (index === -1) return;
  state.notes.splice(index, 1);
  markDirty();
  render();
  showToast("Nota eliminada definitivamente");
}

async function emptyTrash() {
  const count = trashNoteCount();
  if (count === 0) return;
  const confirmed = await confirmDialog(
    `¿Vaciar la papelera? Se eliminarán ${count} ${count === 1 ? "nota" : "notas"} definitivamente.`,
    {
      title: "Vaciar papelera",
      confirmLabel: "Vaciar papelera",
      cancelLabel: "Cancelar",
      danger: true,
    },
  );
  if (!confirmed) return;

  state.notes = state.notes.filter((note) => !note.deleted);
  markDirty();
  render();
  showToast("Papelera vaciada");
}

/* ---------- Eventos ---------- */

dom.authForm.addEventListener("submit", handleAuthSubmit);
dom.btnForget.addEventListener("click", handleForgetCredentials);

dom.btnSync.addEventListener("click", manualSync);
dom.btnLogout.addEventListener("click", logout);
dom.fabNew.addEventListener("click", createNote);

dom.searchInput.addEventListener("input", () => {
  state.search = dom.searchInput.value;
  renderList();
});
dom.btnClearSearch.addEventListener("click", () => {
  state.search = "";
  dom.searchInput.value = "";
  renderList();
  dom.searchInput.focus();
});

dom.btnOpenTrash.addEventListener("click", openTrash);
dom.btnTrashBack.addEventListener("click", backFromTrash);
dom.btnEmptyTrash.addEventListener("click", emptyTrash);

dom.btnEditorBack.addEventListener("click", backFromEditor);
dom.btnPinNote.addEventListener("click", togglePin);
dom.btnTrashNote.addEventListener("click", trashSelected);
dom.noteTitle.addEventListener("input", handleEditorInput);
dom.noteBody.addEventListener("input", handleEditorInput);
dom.noteTitle.addEventListener("keydown", (event) => {
  if (event.key === "Enter") {
    event.preventDefault();
    dom.noteBody.focus();
  }
});

window.addEventListener("online", () => {
  if (!state.unlocked) return;
  if (state.dirty) {
    scheduleSync(150);
  } else if (dom.syncStatus.dataset.state === "error") {
    setSyncStatus(state.lastSyncAt ? "synced" : "idle", state.lastSyncAt ? lastSyncLabel() : "En línea");
  }
});

window.addEventListener("offline", () => {
  if (state.unlocked) setSyncStatus("error", "Sin conexión");
});

document.addEventListener("visibilitychange", () => {
  if (!state.unlocked) return;
  if (document.visibilityState === "hidden") {
    flushEditor();
    if (state.dirty) {
      clearSyncTimer();
      syncNow({ force: false });
    }
  } else {
    if (state.api) {
      state.api.acquireLock(state.device, nowSeconds(), true).catch(() => {});
    }
    if (state.dirty) scheduleSync(200);
  }
});

window.addEventListener("pagehide", () => {
  releaseLockKeepalive();
});

window.addEventListener("pageshow", (event) => {
  if (!event.persisted || !state.unlocked || !state.api) return;
  state.api.acquireLock(state.device, nowSeconds(), true).catch(() => {});
  if (state.dirty) scheduleSync(200);
});

/* ---------- Arranque ---------- */

function registerServiceWorker() {
  if (!("serviceWorker" in navigator)) return;
  window.addEventListener("load", () => {
    navigator.serviceWorker.register("./sw.js").catch((error) => {
      console.warn("No se pudo registrar el service worker:", error);
    });
  });
}

function initialize() {
  registerServiceWorker();
  setHidden(dom.appScreen, true);
  setHidden(dom.authScreen, false);
  setSyncStatus("idle", "");

  const stored = loadCredentials();
  dom.pinInput.value = stored.pin;
  dom.keyInput.value = stored.key;
  setAuthError("");
  updateAuthChrome();

  if (stored.pin && stored.key) {
    unlock(stored.pin, stored.key);
  }
}

initialize();
