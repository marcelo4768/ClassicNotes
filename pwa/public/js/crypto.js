/**
 * Cifrado compatible byte a byte con src/crypto.rs de Classic Notes:
 *
 *   clave   = PBKDF2-HMAC-SHA256(password_utf8, salt, 100_000, 32 bytes)
 *   cifrado = AES-256-GCM(clave, nonce_12, plaintext_utf8, tag_128)
 *   salida  = salt(16) || nonce(12) || ciphertext || tag(16)
 *
 * WebCrypto devuelve ciphertext||tag en el mismo orden que el crate aes-gcm,
 * por lo que no hay que invertir ni mover el tag.
 */

const SALT_LEN = 16;
const NONCE_LEN = 12;
const TAG_LEN = 16;
const ITERATIONS = 100_000;
const KEY_LENGTH_BITS = 256;
const TAG_LENGTH_BITS = 128;

const encoder = new TextEncoder();
// ignoreBOM: true conserva un posible U+FEFF igual que String::from_utf8 en Rust.
const decoder = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true });

async function deriveKey(password, salt) {
  const baseKey = await crypto.subtle.importKey(
    "raw",
    encoder.encode(password),
    "PBKDF2",
    false,
    ["deriveKey"],
  );

  return crypto.subtle.deriveKey(
    {
      name: "PBKDF2",
      salt,
      iterations: ITERATIONS,
      hash: "SHA-256",
    },
    baseKey,
    { name: "AES-GCM", length: KEY_LENGTH_BITS },
    false,
    ["encrypt", "decrypt"],
  );
}

export async function encryptText(plaintext, password) {
  const salt = crypto.getRandomValues(new Uint8Array(SALT_LEN));
  const nonce = crypto.getRandomValues(new Uint8Array(NONCE_LEN));
  const key = await deriveKey(password, salt);

  const plaintextBytes = encoder.encode(plaintext);
  const ciphertext = new Uint8Array(
    await crypto.subtle.encrypt(
      { name: "AES-GCM", iv: nonce, tagLength: TAG_LENGTH_BITS },
      key,
      plaintextBytes,
    ),
  );

  const output = new Uint8Array(SALT_LEN + NONCE_LEN + ciphertext.byteLength);
  output.set(salt, 0);
  output.set(nonce, SALT_LEN);
  output.set(ciphertext, SALT_LEN + NONCE_LEN);
  return output;
}

export async function decryptText(data, password) {
  const bytes = data instanceof Uint8Array ? data : new Uint8Array(data);
  if (bytes.byteLength < SALT_LEN + NONCE_LEN + TAG_LEN) {
    throw new Error("Archivo cifrado inválido o corrupto");
  }

  const salt = bytes.slice(0, SALT_LEN);
  const nonce = bytes.slice(SALT_LEN, SALT_LEN + NONCE_LEN);
  const ciphertext = bytes.slice(SALT_LEN + NONCE_LEN);
  const key = await deriveKey(password, salt);

  let plaintext;
  try {
    plaintext = await crypto.subtle.decrypt(
      { name: "AES-GCM", iv: nonce, tagLength: TAG_LENGTH_BITS },
      key,
      ciphertext,
    );
  } catch {
    throw new Error("Contraseña incorrecta o archivo dañado");
  }

  try {
    return decoder.decode(plaintext);
  } catch {
    throw new Error("UTF-8 inválido");
  }
}
