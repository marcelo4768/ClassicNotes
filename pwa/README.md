# Classic Notes PWA

Cliente web instalable (PWA) para **Cloudflare Pages + Pages Functions + R2**, compatible byte a byte con la app de escritorio `classic-notes` en Rust.

No requiere claves S3 en el navegador: el frontend habla con `/api/*` y la Function usa el binding nativo `env.NOTAS_BUCKET`.

## Compatibilidad con Rust

### Objetos en R2

| Objeto | Contenido |
| --- | --- |
| `notas.enc` | `salt(16) || nonce(12) || AES-256-GCM(ciphertext || tag 16)` |
| `lock.json` | `{"device":"...","timestamp":<unix_segundos>}` |

### Cifrado (`src/crypto.rs`)

- Clave: `PBKDF2-HMAC-SHA256(password_utf8, salt, 100_000 iteraciones, 32 bytes)`.
- Cifrado: `AES-256-GCM`, nonce de 12 bytes, tag de 128 bits.
- Salida: salt (16 B) + nonce (12 B) + ciphertext + tag (16 B), en ese orden.
- `crypto.rs` no usa el PIN: usa la **contraseña maestra** (`password` / `master_password`). En la PWA ese campo se llama **Clave de cifrado** y se usa localmente con WebCrypto; nunca se envía al servidor.
- El PIN (`APP_PIN`) solo autentica las peticiones contra la API.

### Texto plano (`src/storage.rs`)

```text
=== NOTE | id:1 | pinned:1 | deleted:0 | order:0 | updated:1700000000 ===
Título
Cuerpo de la nota

```

- Cada nota se separa con dos saltos de línea.
- `order` se reescribe con el índice actual al serializar (`serialize_notes`).
- `deleted:1` mueve la nota a la papelera; al eliminar definitivamente se quita el bloque del arreglo.
- Si no hay notas activas, `parse_notes` crea la nota de bienvenida con `id = max(id) + 1`.
- Los saltos de línea, `trim_end`, títulos (`raw_title`) y cuerpos (`body`) siguen la misma semántica que Rust.

### Lock (`src/sync.rs`)

- Mismo `lock.json` y misma regla de 180 segundos.
- La PWA adquiere el lock al entrar, lo renueva cada 60 s y antes de cada subida, y lo libera al salir o cerrar la página.
- Si otro dispositivo estuvo activo hace menos de 180 s, la API responde `409 LOCKED` y la PWA pide confirmación para forzar el bloqueo.

## Estructura

```text
pwa/
├── functions/
│   └── api/
│       └── [[route]].js      # API Pages Functions + binding env.NOTAS_BUCKET
├── public/
│   ├── index.html
│   ├── styles.css
│   ├── app.js
│   ├── js/
│   │   ├── api.js            # fetch con Authorization: Bearer <PIN>
│   │   ├── crypto.js         # AES-256-GCM + PBKDF2 compatible con crypto.rs
│   │   └── notes.js          # parser/serializer compatible con storage.rs
│   ├── assets/
│   │   ├── icon.svg
│   │   └── icon.png
│   ├── manifest.json
│   ├── sw.js
│   ├── _headers
│   └── _routes.json
├── wrangler.toml
├── .dev.vars.example
└── README.md
```

## Despliegue en Cloudflare Pages

### Opción A: panel de Cloudflare (Git)

1. Crea el bucket R2 `notas-privadas` (o usa el que ya tiene la app de escritorio).
2. En **Workers & Pages → Create → Pages → Connect to Git**, selecciona el repositorio.
3. Configura:
   - **Root directory:** `pwa`
   - **Build command:** *(vacío)*
   - **Build output directory:** `public`
4. En **Settings → Bindings → R2 bucket**, añade:
   - **Variable name:** `NOTAS_BUCKET`
   - **R2 bucket:** `notas-privadas`
5. En **Settings → Environment variables** (Production y Preview), añade el secreto:
   - `APP_PIN` = tu PIN de acceso a la API.
6. Despliega. `public/_routes.json` limita las Functions a `/api/*`; el resto se sirve como estático.

### Opción B: Wrangler (CLI)

```bash
cd pwa
npx wrangler pages project create classic-notes-pwa --production-branch main
npx wrangler pages secret put APP_PIN --project-name classic-notes-pwa
npx wrangler pages deploy --project-name classic-notes-pwa
```

`wrangler.toml` ya declara el binding:

```toml
[[r2_buckets]]
binding = "NOTAS_BUCKET"
bucket_name = "notas-privadas"
```

Si tu bucket tiene otro nombre, cámbialo en `wrangler.toml` o en el panel de Pages.

### Desarrollo local

```bash
cd pwa
cp .dev.vars.example .dev.vars
# Edita APP_PIN en .dev.vars
npx wrangler pages dev
```

`.dev.vars` está en `.gitignore`; no lo subas al repositorio.

## API

Todas las rutas exigen `Authorization: Bearer <APP_PIN>`. Si `APP_PIN` no está configurado, la API responde `500 APP_PIN_NOT_CONFIGURED`.

| Método y ruta | Descripción |
| --- | --- |
| `GET /api/notes` | Descarga `notas.enc` en binario. `404` si aún no existe. |
| `PUT /api/notes` | Sube `notas.enc` (cuerpo binario, mínimo 44 B, máximo 10 MiB). |
| `DELETE /api/notes` | Elimina el objeto `notas.enc` completo. |
| `GET /api/lock` | Lee `lock.json`. |
| `PUT /api/lock` | Adquiere/renueva el lock: `{ "device": "...", "timestamp": 1700000000, "force": false }`. |
| `DELETE /api/lock` | Libera el lock. |

La UI elimina notas moviéndolas a la papelera (`deleted:1`) y, al vaciar la papelera o eliminar definitivamente, reescribe `notas.enc` sin esos bloques. La ruta `DELETE /api/notes` queda disponible para borrar todo el archivo desde un cliente autorizado.

## Seguridad y privacidad

- El PIN de la API y la clave de cifrado se guardan en `localStorage` de este dispositivo, como se solicitó. Usa **Salir** para borrarlos en un dispositivo compartido.
- La clave de cifrado nunca se envía al servidor; el cifrado y descifrado ocurren en el navegador.
- El servidor solo ve `notas.enc` cifrado, `lock.json` y el PIN en la cabecera `Authorization`.
- Las respuestas de la API llevan `Cache-Control: no-store`; el service worker nunca cachea `/api/*`.
- `_headers` aplica CSP estricta (`script-src 'self'`, sin scripts inline) y cabeceras `nosniff`, `no-referrer` y `X-Frame-Options: DENY`.
- El service worker cachea solo el shell estático para que la PWA abra sin red; las notas requieren conexión para sincronizar.
