use chrono::Local;
use s3::bucket::Bucket;
use s3::creds::Credentials;
use s3::Region;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct R2Config {
    pub account_endpoint: String,
    pub bucket_name: String,
    pub access_key_id: String,
    pub secret_access_key: String,
    pub device_name: String,
    #[serde(default)]
    pub master_password: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LockInfo {
    pub device: String,
    pub timestamp: i64,
}

pub fn config_path() -> PathBuf {
    let mut dir = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    dir.push("cosmic-notes");
    let _ = fs::create_dir_all(&dir);
    dir.push("config.json");
    dir
}

pub fn load_or_init_config() -> Result<R2Config, String> {
    let path = config_path();
    if !path.exists() {
        let template = R2Config {
            account_endpoint: "https://TU_ID_DE_cloudflarestorage.com".into(),
            bucket_name: "notas-privadas".into(),
            access_key_id: "TU_ACCESS_KEY_ID".into(),
            secret_access_key: "TU_SECRET_ACCESS_KEY".into(),
            device_name: "CachyOS-COSMIC".into(),
            master_password: None,
        };
        let json = serde_json::to_string_pretty(&template).unwrap();
        fs::write(&path, json).map_err(|e| e.to_string())?;
        return Err(format!(
            "Configura tus claves de Cloudflare R2 en: {}",
            path.display()
        ));
    }
    let content = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    serde_json::from_str(&content).map_err(|e| format!("Error en config.json: {e}"))
}

pub fn save_config(cfg: &R2Config) -> Result<(), String> {
    let path = config_path();
    let json = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| e.to_string())
}

fn get_bucket(cfg: &R2Config) -> Result<Box<Bucket>, String> {
    let region = Region::Custom {
        region: "auto".into(),
        endpoint: cfg.account_endpoint.clone(),
    };
    let creds = Credentials::new(
        Some(&cfg.access_key_id),
        Some(&cfg.secret_access_key),
        None,
        None,
        None,
    )
    .map_err(|e| e.to_string())?;

    Bucket::new(&cfg.bucket_name, region, creds)
        .map(|b| b.with_path_style())
        .map_err(|e| e.to_string())
}

pub async fn acquire_lock(cfg: &R2Config, force: bool) -> Result<(), String> {
    let bucket = get_bucket(cfg)?;
    let now = Local::now().timestamp();

    if !force {
        if let Ok(resp) = bucket.get_object("session_lock_profile_1.json").await {
            if resp.status_code() == 200 {
                if let Ok(lock) = serde_json::from_slice::<LockInfo>(resp.bytes()) {
                    // Si otro dispositivo estuvo activo hace menos de 3 minutos (180s)
                    if lock.device != cfg.device_name && (now - lock.timestamp).abs() < 180 {
                        return Err(format!(
                            "Sesión activa en '{}'. Cierra la otra app o fuerza el bloqueo.",
                            lock.device
                        ));
                    }
                }
            }
        }
    }

    let my_lock = LockInfo {
        device: cfg.device_name.clone(),
        timestamp: now,
    };
    let payload = serde_json::to_vec(&my_lock).unwrap();
    bucket
        .put_object("session_lock_profile_1.json", &payload)
        .await
        .map_err(|e| format!("Error al escribir session_lock_profile_1.json: {e}"))?;
    Ok(())
}

pub async fn release_lock(cfg: &R2Config) {
    if let Ok(bucket) = get_bucket(cfg) {
        let _ = bucket.delete_object("session_lock_profile_1.json").await;
    }
}

pub async fn download_encrypted(cfg: &R2Config) -> Result<Option<Vec<u8>>, String> {
    let bucket = get_bucket(cfg)?;
    match bucket.get_object("notas.enc").await {
        Ok(resp) if resp.status_code() == 200 => Ok(Some(resp.bytes().to_vec())),
        Ok(resp) if resp.status_code() == 404 => Ok(None),
        Ok(resp) => Err(format!("HTTP {} al descargar notas.enc", resp.status_code())),
        Err(_) => Ok(None), // Si aún no existe el archivo en el bucket vacío
    }
}

pub async fn upload_encrypted(cfg: &R2Config, data: &[u8]) -> Result<(), String> {
    let bucket = get_bucket(cfg)?;
    bucket
        .put_object("notas.enc", data)
        .await
        .map_err(|e| format!("Error al subir notas.enc: {e}"))?;
    Ok(())
}
