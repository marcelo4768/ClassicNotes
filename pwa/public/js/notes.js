/**
 * Serialización y utilidades de notas compatibles con src/storage.rs.
 *
 * Formato de texto plano (dentro de notas.enc):
 *
 *   === NOTE | id:1 | pinned:0 | deleted:0 | order:0 | updated:1700000000 ===
 *   Título
 *   Cuerpo...
 *
 * Cada nota termina con dos saltos de línea. `order` se reescribe con el
 * índice actual al serializar, exactamente como hace serialize_notes().
 */

export const WELCOME_CONTENT =
  "Bienvenido a tus notas cifradas\nEscribe aquí en texto plano...";

export function nowSeconds() {
  return Math.floor(Date.now() / 1000);
}

function parseUnsigned(value, fallback) {
  return /^\d+$/.test(value) ? Number(value) : fallback;
}

function parseSigned(value, fallback) {
  return /^[+-]?\d+$/.test(value) ? Number(value) : fallback;
}

function trimEndLikeRust(text) {
  return String(text).trimEnd();
}

function parseHeader(line, notesCount, now) {
  const inner = line.slice("=== NOTE |".length, line.length - 3).trim();
  let id = 1;
  let pinned = false;
  let deleted = false;
  let order = notesCount;
  let updated = now;

  for (const part of inner.split("|")) {
    const colon = part.indexOf(":");
    if (colon === -1) continue;
    const key = part.slice(0, colon).trim();
    const value = part.slice(colon + 1).trim();
    if (key === "id") {
      id = parseUnsigned(value, 1);
    } else if (key === "pinned") {
      pinned = value === "1";
    } else if (key === "deleted") {
      deleted = value === "1";
    } else if (key === "order") {
      order = parseUnsigned(value, order);
    } else if (key === "updated") {
      updated = parseSigned(value, updated);
    }
  }

  return { id, pinned, deleted, order, updated };
}

export function parseNotes(rawText) {
  const text = typeof rawText === "string" ? rawText : "";
  const notes = [];
  const now = nowSeconds();
  let currentMeta = null;
  let currentLines = [];

  const flush = () => {
    if (!currentMeta) return;
    const content = trimEndLikeRust(currentLines.join("\n"));
    notes.push({ ...currentMeta, content });
    currentMeta = null;
    currentLines = [];
  };

  // Equivalente a str::lines(): separa por \n o \r\n y no deja un \r final.
  const lines = text.split(/\r?\n/);
  for (const line of lines) {
    if (line.startsWith("=== NOTE |") && line.endsWith("===")) {
      flush();
      currentMeta = parseHeader(line, notes.length, now);
    } else if (currentMeta) {
      currentLines.push(line);
    }
  }
  flush();

  if (!notes.some((note) => !note.deleted)) {
    const maxId = notes.reduce((max, note) => Math.max(max, note.id), 0);
    notes.push({
      id: maxId + 1,
      pinned: false,
      deleted: false,
      order: 0,
      updated: now,
      content: WELCOME_CONTENT,
    });
  }

  return notes;
}

export function serializeNotes(notes) {
  let out = "";
  notes.forEach((note, index) => {
    out +=
      `=== NOTE | id:${note.id} | pinned:${note.pinned ? 1 : 0} | ` +
      `deleted:${note.deleted ? 1 : 0} | order:${index} | updated:${note.updated} ===\n` +
      `${trimEndLikeRust(note.content)}\n\n`;
  });
  return out;
}

export function sortNotes(notes) {
  notes.sort((a, b) => {
    if (a.pinned !== b.pinned) return a.pinned ? -1 : 1;
    return a.order - b.order;
  });
  return notes;
}

export function rawTitle(content) {
  const value = typeof content === "string" ? content : "";
  return value.split(/\r?\n/, 1)[0];
}

export function noteRawTitle(note) {
  return rawTitle(note.content);
}

export function noteTitle(note) {
  const title = rawTitle(note.content).trim();
  return title || "Nueva nota";
}

export function noteBody(note) {
  const content = typeof note.content === "string" ? note.content : "";
  const newline = content.indexOf("\n");
  return newline === -1 ? "" : content.slice(newline + 1);
}

export function notePreview(note, maxLength = 130) {
  const body = noteBody(note).replace(/\s+/g, " ").trim();
  if (body.length <= maxLength) return body;
  return `${body.slice(0, Math.max(0, maxLength - 1)).trimEnd()}…`;
}

export function setNoteParts(note, title, body) {
  const cleanTitle = String(title).replace(/[\r\n]/g, " ");
  note.content = `${cleanTitle}\n${body}`;
}

export function formatNoteDate(updated) {
  const date = new Date(Number(updated) * 1000);
  if (Number.isNaN(date.getTime())) return "Sin fecha";
  const pad = (value) => String(value).padStart(2, "0");
  return (
    `${pad(date.getDate())}/${pad(date.getMonth() + 1)}/${date.getFullYear()} ` +
    `${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`
  );
}

export function createNewNote(notes, now = nowSeconds()) {
  for (const note of notes) {
    note.order += 1;
  }
  const id = notes.reduce((max, note) => Math.max(max, note.id), 0) + 1;
  const note = {
    id,
    pinned: false,
    deleted: false,
    order: 0,
    updated: now,
    content: "\n",
  };
  notes.push(note);
  sortNotes(notes);
  return note;
}
