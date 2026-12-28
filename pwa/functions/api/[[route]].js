/**
 * API de Classic Notes PWA sobre Cloudflare Pages Functions (Multi-perfil).
 *
 * - APP_PIN   -> notas.enc y session_lock_profile_1.json (raíz, perfil 1)
 * - APP_PIN_2 -> perfil2/notas.enc y perfil2/session_lock_profile_2.json (segundo usuario)
 * - Los bloqueos de sesión están completamente separados por perfil:
     el perfil 1 usa session_lock_profile_1.json en la raíz,
     el perfil 2 usa perfil2/session_lock_profile_2.json.
 *   No hay interferencia entre perfiles.
 */

const LOCK_TTL_SECONDS = 180;
const MAX_NOTES_BYTES = 10 * 1024 * 1024;
const MIN_ENCRYPTED_BYTES = 16 + 12 + 16;

function baseHeaders() {
  return new Headers({
    "Cache-Control": "no-store",
    "X-Content-Type-Options": "nosniff",
    "Referrer-Policy": "no-referrer",
  });
}

function jsonResponse(status, payload, extraHeaders = {}) {
  const headers = baseHeaders();
  headers.set("Content-Type", "application/json; charset=utf-8");
  for (const [name, value] of Object.entries(extraHeaders)) {
    headers.set(name, value);
  }
  return new Response(JSON.stringify(payload), { status, headers });
}

function errorResponse(status, code, message, extraHeaders = {}) {
  return jsonResponse(status, { ok: false, error: code, message }, extraHeaders);
}

async function sha256(value) {
  const digest = await crypto.subtle.digest(
    "SHA-256",
    new TextEncoder().encode(value),
  );
  return new Uint8Array(digest);
}

function timingSafeEqual(a, b) {
  if (a.length !== b.length) return false;
  let diff = 0;
  for (let i = 0; i < a.length; i += 1) {
    diff |= a[i] ^ b[i];
  }
  return diff === 0;
}

async function checkAuthorization(request, env) {
  const expectedPin1 = env.APP_PIN;
  const expectedPin2 = env.APP_PIN_2;

  if (typeof expectedPin1 !== "string" || expectedPin1.length === 0) {
    return {
      ok: false,
      response: errorResponse(
        500,
        "APP_PIN_NOT_CONFIGURED",
        "Falta configurar la variable de entorno APP_PIN en Cloudflare Pages.",
      ),
    };
  }

  if (!env.NOTAS_BUCKET) {
    return {
      ok: false,
      response: errorResponse(
        500,
        "R2_NOT_CONFIGURED",
        "Falta el binding R2 NOTAS_BUCKET en Cloudflare Pages.",
      ),
    };
  }

  const authorization = request.headers.get("Authorization") || "";
  const match = /^Bearer[ \t]+(.+)$/i.exec(authorization);
  if (!match) {
    return {
      ok: false,
      response: errorResponse(
        401,
        "UNAUTHORIZED",
        "Debes enviar Authorization: Bearer <PIN>.",
        { "WWW-Authenticate": 'Bearer realm="classic-notes"' },
      ),
    };
  }

  const receivedHash = await sha256(match[1]);

  // Perfil 1 (tú): lee y escribe en la raíz del bucket
  const hash1 = await sha256(expectedPin1);
  if (timingSafeEqual(receivedHash, hash1)) {
    return { ok: true, prefix: "" };
  }

  // Perfil 2 (otra persona): lee y escribe dentro de perfil2/
  if (typeof expectedPin2 === "string" && expectedPin2.length > 0) {
    const hash2 = await sha256(expectedPin2);
    if (timingSafeEqual(receivedHash, hash2)) {
      return { ok: true, prefix: "perfil2/" };
    }
  }

  return {
    ok: false,
    response: errorResponse(
      401,
      "UNAUTHORIZED",
      "PIN incorrecto.",
      { "WWW-Authenticate": 'Bearer realm="classic-notes"' },
    ),
  };
}

async function readLock(bucket, lockKey) {
  const object = await bucket.get(lockKey);
  if (!object) return null;
  try {
    const lock = await object.json();
    if (
      lock &&
      typeof lock === "object" &&
      typeof lock.device === "string" &&
      Number.isFinite(lock.timestamp)
    ) {
      return { device: lock.device, timestamp: Math.trunc(lock.timestamp) };
    }
  } catch {
    // Un session_lock*.json ilegible se ignora, igual que en sync.rs.
  }
  return null;
}

async function handleNotes(request, bucket, notesKey) {
  const method = request.method.toUpperCase();

  if (method === "GET") {
    const object = await bucket.get(notesKey);
    if (!object) {
      return errorResponse(404, "NOT_FOUND", "notas.enc todavía no existe en R2.");
    }
    const bytes = await object.arrayBuffer();
    const headers = baseHeaders();
    headers.set("Content-Type", "application/octet-stream");
    headers.set("Content-Length", String(bytes.byteLength));
    if (object.httpEtag) headers.set("ETag", object.httpEtag);
    return new Response(bytes, { status: 200, headers });
  }

  if (method === "PUT") {
    const contentLength = request.headers.get("Content-Length");
    if (contentLength !== null) {
      const declared = Number(contentLength);
      if (Number.isFinite(declared) && declared > MAX_NOTES_BYTES) {
        return errorResponse(
          413,
          "PAYLOAD_TOO_LARGE",
          "notas.enc supera el límite permitido de 10 MiB.",
        );
      }
    }

    const bytes = await request.arrayBuffer();
    if (bytes.byteLength < MIN_ENCRYPTED_BYTES) {
      return errorResponse(
        400,
        "INVALID_PAYLOAD",
        "El cuerpo debe ser notas.enc cifrado (salt 16 + nonce 12 + AES-GCM con tag).",
      );
    }
    if (bytes.byteLength > MAX_NOTES_BYTES) {
      return errorResponse(
        413,
        "PAYLOAD_TOO_LARGE",
        "notas.enc supera el límite permitido de 10 MiB.",
      );
    }

    await bucket.put(notesKey, bytes, {
      httpMetadata: {
        contentType: "application/octet-stream",
        cacheControl: "no-store",
      },
    });

    return jsonResponse(200, {
      ok: true,
      key: notesKey,
      size: bytes.byteLength,
    });
  }

  if (method === "DELETE") {
    await bucket.delete(notesKey);
    return jsonResponse(200, { ok: true, key: notesKey, deleted: true });
  }

  return errorResponse(405, "METHOD_NOT_ALLOWED", "Método no permitido.", {
    Allow: "GET, PUT, DELETE",
  });
}

async function handleLock(request, bucket, lockKey) {
  const method = request.method.toUpperCase();

  if (method === "GET") {
    const object = await bucket.get(lockKey);
    if (!object) {
      return errorResponse(404, "NOT_FOUND", "El archivo de bloqueo no existe en R2.");
    }
    const bytes = await object.arrayBuffer();
    const headers = baseHeaders();
    headers.set("Content-Type", "application/json; charset=utf-8");
    headers.set("Content-Length", String(bytes.byteLength));
    return new Response(bytes, { status: 200, headers });
  }

  if (method === "PUT") {
    let body;
    try {
      body = await request.json();
    } catch {
      return errorResponse(400, "INVALID_JSON", "El cuerpo debe ser JSON válido.");
    }

    if (
      !body ||
      typeof body !== "object" ||
      typeof body.device !== "string" ||
      !Number.isFinite(body.timestamp)
    ) {
      return errorResponse(
        400,
        "INVALID_LOCK",
        "session_lock*.json requiere { device: string, timestamp: number }.",
      );
    }

    const device = body.device.trim();
    if (device.length === 0 || device.length > 120) {
      return errorResponse(
        400,
        "INVALID_DEVICE",
        "device debe tener entre 1 y 120 caracteres.",
      );
    }

    const timestamp = Math.trunc(body.timestamp);
    const force = body.force === true;
    const existing = await readLock(bucket, lockKey);
    const now = Math.floor(Date.now() / 1000);

    if (
      !force &&
      existing &&
      existing.device !== device &&
      Math.abs(now - existing.timestamp) < LOCK_TTL_SECONDS
    ) {
      return jsonResponse(409, {
        ok: false,
        error: "LOCKED",
        message: `Sesión activa en '${existing.device}'. Cierra la otra app o fuerza el bloqueo.`,
        lock: existing,
      });
    }

    const lock = { device, timestamp };
    await bucket.put(lockKey, new TextEncoder().encode(JSON.stringify(lock)), {
      httpMetadata: {
        contentType: "application/json",
        cacheControl: "no-store",
      },
    });

    return jsonResponse(200, { ok: true, key: lockKey, lock });
  }

  if (method === "DELETE") {
    await bucket.delete(lockKey);
    return jsonResponse(200, { ok: true, key: lockKey, deleted: true });
  }

  return errorResponse(405, "METHOD_NOT_ALLOWED", "Método no permitido.", {
    Allow: "GET, PUT, DELETE",
  });
}

export async function onRequest(context) {
  const { request, env } = context;

  try {
    const authorization = await checkAuthorization(request, env);
    if (!authorization.ok) return authorization.response;

    const notesKey = `${authorization.prefix}notas.enc`;
    // Lock file name depends on perfil: profile 1 usa session_lock_profile_1.json, profile 2 usa perfil2/session_lock_profile_2.json
    const lockKey = authorization.prefix === "perfil2/"
      ? `${authorization.prefix}session_lock_profile_2.json`
      : `session_lock_profile_1.json`;

    const url = new URL(request.url);
    let route = url.pathname.replace(/\/+$/, "");
    if (route === "/api") {
      route = "";
    } else if (route.startsWith("/api/")) {
      route = route.slice("/api/".length);
    }

    if (route === "notes") {
      return await handleNotes(request, env.NOTAS_BUCKET, notesKey);
    }
    if (route === "lock") {
      return await handleLock(request, env.NOTAS_BUCKET, lockKey);
    }

    return errorResponse(404, "NOT_FOUND", "Ruta de API no encontrada.");
  } catch (error) {
    console.error("classic-notes-pwa API error:", error);
    return errorResponse(
      500,
      "INTERNAL_ERROR",
      "No se pudo completar la operación con R2.",
    );
  }
}
