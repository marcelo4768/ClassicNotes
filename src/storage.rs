use chrono::{DateTime, Local, TimeZone};

#[derive(Debug, Clone)]
pub struct Note {
    pub id: u64,
    pub pinned: bool,
    pub deleted: bool,
    pub order: usize,
    pub updated: i64,
    pub content: String,
}

impl Note {
    pub fn title(&self) -> String {
        self.content
            .lines()
            .next()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty())
            .unwrap_or("Nueva nota")
            .to_string()
    }

    pub fn raw_title(&self) -> String {
        self.content.lines().next().unwrap_or("").to_string()
    }

    pub fn body(&self) -> String {
        match self.content.split_once('\n') {
            Some((_, rest)) => rest.to_string(),
            None => String::new(),
        }
    }

    pub fn set_parts(&mut self, title: &str, body: &str) {
        let clean_title = title.replace(['\n', '\r'], " ");
        self.content = format!("{clean_title}\n{body}");
    }

    pub fn formatted_date(&self) -> String {
        Local
            .timestamp_opt(self.updated, 0)
            .single()
            .map(|dt: DateTime<Local>| dt.format("%d/%m/%Y %H:%M:%S").to_string())
            .unwrap_or_else(|| "Sin fecha".into())
    }
}

pub fn parse_notes(raw_text: &str) -> Vec<Note> {
    let mut notes = Vec::new();
    let mut current_meta: Option<(u64, bool, bool, usize, i64)> = None;
    let mut current_lines: Vec<&str> = Vec::new();

    for line in raw_text.lines() {
        if line.starts_with("=== NOTE |") && line.ends_with("===") {
            if let Some((id, pinned, deleted, order, updated)) = current_meta.take() {
                notes.push(Note { id, pinned, deleted, order, updated, content: current_lines.join("\n").trim_end().to_string() });
                current_lines.clear();
            }
            let inner = line.trim_start_matches("=== NOTE |").trim_end_matches("===").trim();
            let (mut id, mut pinned, mut deleted, mut order, mut updated) = (1, false, false, notes.len(), Local::now().timestamp());
            for part in inner.split('|') {
                let kv: Vec<&str> = part.trim().splitn(2, ':').collect();
                if kv.len() == 2 {
                    match kv[0].trim() {
                        "id" => id = kv[1].trim().parse().unwrap_or(1),
                        "pinned" => pinned = kv[1].trim() == "1",
                        "deleted" => deleted = kv[1].trim() == "1",
                        "order" => order = kv[1].trim().parse().unwrap_or(order),
                        "updated" => updated = kv[1].trim().parse().unwrap_or(updated),
                        _ => {}
                    }
                }
            }
            current_meta = Some((id, pinned, deleted, order, updated));
        } else if current_meta.is_some() {
            current_lines.push(line);
        }
    }

    if let Some((id, pinned, deleted, order, updated)) = current_meta {
        notes.push(Note { id, pinned, deleted, order, updated, content: current_lines.join("\n").trim_end().to_string() });
    }

    if !notes.iter().any(|n| !n.deleted) {
        notes.push(Note {
            id: notes.iter().map(|n| n.id).max().unwrap_or(0) + 1,
            pinned: false,
            deleted: false,
            order: 0,
            updated: Local::now().timestamp(),
            content: "Bienvenido a tus notas cifradas\nEscribe aquí en texto plano...".into(),
        });
    }
    notes
}

pub fn serialize_notes(notes: &[Note]) -> String {
    let mut out = String::new();
    for (idx, note) in notes.iter().enumerate() {
        out.push_str(&format!(
            "=== NOTE | id:{} | pinned:{} | deleted:{} | order:{} | updated:{} ===\n{}\n\n",
            note.id,
            if note.pinned { 1 } else { 0 },
            if note.deleted { 1 } else { 0 },
            idx,
            note.updated,
            note.content.trim_end()
        ));
    }
    out
}
