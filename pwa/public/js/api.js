/**
 * Cliente de la API de Pages Functions. El PIN solo viaja en la cabecera
 * Authorization y nunca se incluye en la URL ni en el service worker.
 */

export class ApiError extends Error {
  constructor(message, { status = 0, code = "ERROR", payload = null } = {}) {
    super(message);
    this.name = "ApiError";
    this.status = status;
    this.code = code;
    this.payload = payload;
  }
}

function fallbackMessage(status) {
  if (status === 401) return "PIN incorrecto.";
  if (status === 404) return "El recurso no existe en R2.";
  if (status === 409) return "Sesión activa en otro dispositivo.";
  if (status === 413) return "El archivo es demasiado grande.";
  if (status >= 500) return "Error del servidor.";
  return "No se pudo completar la solicitud.";
}

export class NotesApi {
  constructor(pin) {
    this.pin = pin;
  }

  async request(
    route,
    { method = "GET", body, headers, allow404 = false, keepalive = false } = {},
  ) {
    const requestHeaders = new Headers(headers || {});
    requestHeaders.set("Authorization", `Bearer ${this.pin}`);

    let response;
    try {
      response = await fetch(`/api/${route}`, {
        method,
        headers: requestHeaders,
        body,
        cache: "no-store",
        credentials: "same-origin",
        keepalive,
      });
    } catch {
      throw new ApiError("No se pudo conectar con el servidor.", {
        status: 0,
        code: "NETWORK_ERROR",
      });
    }

    if (!response.ok && !(allow404 && response.status === 404)) {
      let payload = null;
      try {
        payload = await response.json();
      } catch {
        // Respuesta no JSON (por ejemplo, un error de la plataforma).
      }
      const message =
        payload && typeof payload.message === "string"
          ? payload.message
          : fallbackMessage(response.status);
      const code =
        payload && typeof payload.error === "string"
          ? payload.error
          : `HTTP_${response.status}`;
      throw new ApiError(message, {
        status: response.status,
        code,
        payload,
      });
    }

    return response;
  }

  async downloadNotes() {
    const response = await this.request("notes", {
      method: "GET",
      allow404: true,
    });
    if (response.status === 404) return null;
    return new Uint8Array(await response.arrayBuffer());
  }

  async uploadNotes(encryptedBytes) {
    const response = await this.request("notes", {
      method: "PUT",
      body: encryptedBytes,
      headers: { "Content-Type": "application/octet-stream" },
    });
    return response.json();
  }

  async deleteNotes() {
    const response = await this.request("notes", { method: "DELETE" });
    return response.json();
  }

  async acquireLock(device, timestamp, force = false) {
    const response = await this.request("lock", {
      method: "PUT",
      body: JSON.stringify({ device, timestamp, force }),
      headers: { "Content-Type": "application/json" },
    });
    return response.json();
  }

  async releaseLock({ keepalive = false } = {}) {
    const response = await this.request("lock", {
      method: "DELETE",
      keepalive,
    });
    return response.json();
  }
}
