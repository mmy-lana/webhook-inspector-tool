use crate::errors::{AppError, FieldIssue};
use crate::models::*;
use rusqlite::{params, Connection, Row};
use rusqlite::types::ValueRef;

pub const MAX_ROWS_PER_BIN: i64 = 5000;

pub const BIN_COLS: &str =
    "id, slug, name, created_at, expires_at, ttl_seconds, max_requests, request_count, is_locked, last_activity_at";

fn bin_from_row(r: &Row) -> rusqlite::Result<Bin> {
    Ok(Bin {
        id: r.get(0)?,
        slug: r.get(1)?,
        name: r.get(2)?,
        created_at: r.get(3)?,
        expires_at: r.get(4)?,
        ttl_seconds: r.get(5)?,
        max_requests: r.get(6)?,
        request_count: r.get(7)?,
        is_locked: r.get::<_, i64>(8)? != 0,
        last_activity_at: r.get(9)?,
        capture_url: None,
    })
}

fn summary_from_row(r: &Row) -> rusqlite::Result<RequestSummary> {
    Ok(RequestSummary {
        id: r.get(0)?,
        bin_id: r.get(1)?,
        method: r.get(2)?,
        path: r.get(3)?,
        content_type: r.get(4)?,
        size_bytes: r.get(5)?,
        body_truncated: r.get::<_, i64>(6)? != 0,
        source_ip: r.get(7)?,
        received_at: r.get(8)?,
        seq: r.get(9)?,
        replay_of: r.get(10)?,
    })
}

const SUMMARY_COLS: &str =
    "id, bin_id, method, path, content_type, size_bytes, body_truncated, source_ip, received_at, seq, replay_of";

fn body_bytes(r: &Row, idx: usize) -> rusqlite::Result<Vec<u8>> {
    match r.get_ref(idx)? {
        ValueRef::Blob(b) => Ok(b.to_vec()),
        ValueRef::Text(t) => Ok(t.to_vec()),
        ValueRef::Integer(_) | ValueRef::Real(_) => Ok(Vec::new()),
        ValueRef::Null => Ok(Vec::new()),
    }
}

pub fn get_bin(conn: &Connection, slug: &str) -> Result<Bin, AppError> {
    conn.query_row(
        &format!("SELECT {BIN_COLS} FROM bins WHERE slug = ?1"),
        [slug],
        bin_from_row,
    )
    .map_err(|_| AppError::NotFound { message: format!("bin '{slug}' not found") })
}

pub fn get_bin_by_id(conn: &Connection, id: &str) -> Result<Bin, AppError> {
    conn.query_row(&format!("SELECT {BIN_COLS} FROM bins WHERE id = ?1"), [id], bin_from_row)
        .map_err(|_| AppError::NotFound { message: "bin not found".into() })
}

pub fn list_bins(conn: &Connection, page: i64, limit: i64) -> Result<Vec<Bin>, AppError> {
    let limit = limit.clamp(1, 200);
    let offset = (page.max(1) - 1) * limit;
    let mut stmt = conn.prepare(&format!(
        "SELECT {BIN_COLS} FROM bins ORDER BY created_at DESC LIMIT ?1 OFFSET ?2"
    ))?;
    let rows = stmt
        .query_map(params![limit, offset], bin_from_row)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn is_bin_expired(bin: &Bin) -> bool {
    bin.expires_at
        .as_ref()
        .and_then(|e| chrono::DateTime::parse_from_rfc3339(e).ok())
        .map(|e| e.with_timezone(&chrono::Utc) < chrono::Utc::now())
        .unwrap_or(false)
        || bin
            .last_activity_at
            .as_ref()
            .and_then(|a| chrono::DateTime::parse_from_rfc3339(a).ok())
            .map(|a| {
                a.with_timezone(&chrono::Utc) + chrono::Duration::seconds(bin.ttl_seconds)
                    < chrono::Utc::now()
            })
            .unwrap_or(false)
}

pub fn insert_bin(
    conn: &mut Connection,
    name: Option<String>,
    ttl_seconds: i64,
    max_requests: i64,
    custom_suffix: Option<&str>,
    public_base_url: &str,
) -> Result<Bin, AppError> {
    let issues: Vec<FieldIssue> = Vec::new();
    if ttl_seconds < 60 || ttl_seconds > 604_800 {
        return Err(AppError::Validation {
            message: "ttlSeconds out of range".into(),
            details: vec![FieldIssue {
                field: "ttlSeconds".into(),
                message: "must be between 60 and 604800".into(),
            }],
        });
    }
    if max_requests < 1 || max_requests > 5000 {
        return Err(AppError::Validation {
            message: "maxRequests out of range".into(),
            details: vec![FieldIssue {
                field: "maxRequests".into(),
                message: "must be between 1 and 5000".into(),
            }],
        });
    }
    if let Some(suffix) = custom_suffix {
        if !crate::services::slug::is_valid_custom_suffix(suffix) {
            return Err(AppError::Validation {
                message: "invalid customSuffix".into(),
                details: vec![FieldIssue {
                    field: "customSuffix".into(),
                    message: "must match [a-z0-9-]{3,32}".into(),
                }],
            });
        }
    }
    if !issues.is_empty() {
        return Err(AppError::Validation { message: "validation failed".into(), details: issues });
    }

    let mut slug = crate::services::slug::generate_slug(custom_suffix);
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let mut retries = 0;
    loop {
        let clash: bool = conn
            .query_row("SELECT COUNT(*) FROM bins WHERE slug = ?1", [&slug], |r| r.get::<_, i64>(0))
            .map(|c| c > 0)
            .unwrap_or(false);
        if !clash || retries >= 3 {
            break;
        }
        slug = crate::services::slug::generate_slug(custom_suffix);
        retries += 1;
    }

    conn.execute(
        "INSERT INTO bins (id, slug, name, created_at, expires_at, ttl_seconds, max_requests, request_count, is_locked, last_activity_at)
         VALUES (?1, ?2, ?3, ?4, NULL, ?5, ?6, 0, 0, NULL)",
        params![uuid::Uuid::new_v4().to_string(), slug, name, now, ttl_seconds, max_requests],
    )?;
    let mut bin = get_bin(conn, &slug)?;
    bin.capture_url = Some(format!("{public_base_url}/hook/{}", bin.slug));
    Ok(bin)
}

pub struct PatchBin {
    pub name: Option<String>,
    pub is_locked: Option<bool>,
    pub ttl_seconds: Option<i64>,
    pub max_requests: Option<i64>,
}

pub fn patch_bin(conn: &Connection, slug: &str, patch: PatchBin) -> Result<Bin, AppError> {
    let existing = get_bin(conn, slug)?;
    if patch.ttl_seconds.is_some_and(|t| t < 60 || t > 604_800) {
        return Err(AppError::validation("ttlSeconds must be between 60 and 604800"));
    }
    if patch.max_requests.is_some_and(|m| m < 1 || m > 5000) {
        return Err(AppError::validation("maxRequests must be between 1 and 5000"));
    }
    let name = patch.name.or(existing.name);
    let ttl = patch.ttl_seconds.unwrap_or(existing.ttl_seconds);
    let max = patch.max_requests.unwrap_or(existing.max_requests);
    let locked = patch.is_locked.unwrap_or(existing.is_locked);
    conn.execute(
        "UPDATE bins SET name = ?1, ttl_seconds = ?2, max_requests = ?3, is_locked = ?4 WHERE id = ?5",
        params![name, ttl, max, locked as i64, existing.id],
    )?;
    get_bin(conn, slug)
}

pub fn delete_bin(conn: &Connection, slug: &str) -> Result<(), AppError> {
    let bin = get_bin(conn, slug)?;
    let n = conn.execute("DELETE FROM bins WHERE id = ?1", [&bin.id])?;
    if n == 0 {
        return Err(AppError::not_found("bin not found"));
    }
    Ok(())
}

pub fn clear_bin(conn: &Connection, slug: &str) -> Result<u64, AppError> {
    let bin = get_bin(conn, slug)?;
    let deleted = conn.execute("DELETE FROM requests WHERE bin_id = ?1", [&bin.id])? as u64;
    conn.execute(
        "UPDATE bins SET request_count = 0, last_activity_at = NULL WHERE id = ?1",
        [&bin.id],
    )?;
    Ok(deleted)
}

pub struct NewRequest<'a> {
    pub bin: &'a Bin,
    pub method: String,
    pub path: String,
    pub query_json: serde_json::Value,
    pub headers_json: serde_json::Value,
    pub body: Option<Vec<u8>>,
    pub body_encoding: BodyEncoding,
    pub content_type: Option<String>,
    pub body_truncated: bool,
    pub declared_size: Option<i64>,
    pub source_ip: Option<String>,
    pub user_agent: Option<String>,
    pub replay_of: Option<String>,
}

fn enforce_retention(tx: &Connection, bin: &Bin, incoming_is_truncated_stub: bool) -> rusqlite::Result<()> {
    // Hard truncation stubs do not grow the retention pressure.
    let max = bin.max_requests.min(MAX_ROWS_PER_BIN);
    let count: i64 = tx.query_row(
        "SELECT request_count FROM bins WHERE id = ?1",
        [&bin.id],
        |r| r.get(0),
    )?;
    if count >= max {
        let overflow = count - max + 1;
        tx.execute(
            "DELETE FROM requests WHERE id IN (
               SELECT id FROM requests WHERE bin_id = ?1 ORDER BY seq ASC LIMIT ?2
             )",
            params![bin.id, overflow],
        )?;
        tx.execute(
            "UPDATE bins SET request_count = request_count - ?2 WHERE id = ?1",
            params![bin.id, overflow],
        )?;
    }
    Ok(())
}

/// Insert a captured request + update bin counters in one transaction,
/// trimming oldest rows to honor max_requests. Returns (id, seq, received_at).
pub fn insert_request(
    conn: &mut Connection,
    new: &NewRequest,
) -> Result<(String, i64, String), AppError> {
    let tx = conn.transaction().map_err(AppError::from)?;
    enforce_retention(&tx, new.bin, new.body_truncated && new.body.is_none())?;
    let id = uuid::Uuid::new_v4().to_string();
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let seq: i64 = tx.query_row(
        "SELECT COALESCE(MAX(seq), 0) + 1 FROM requests WHERE bin_id = ?1",
        [&new.bin.id],
        |r| r.get(0),
    )?;
    let size = new.body.as_ref().map(|b| b.len()).unwrap_or(0) as i64;
    let body_stored: Option<Vec<u8>> = new.body.clone();

    tx.execute(
        "INSERT INTO requests (id, bin_id, method, path, query, headers, body, body_encoding, content_type, body_truncated, declared_size, size_bytes, source_ip, user_agent, received_at, seq, replay_of, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?15)",
        params![
            id,
            new.bin.id,
            new.method,
            new.path,
            new.query_json.to_string(),
            new.headers_json.to_string(),
            body_stored,
            new.body_encoding.as_str(),
            new.content_type,
            new.body_truncated as i64,
            new.declared_size,
            size,
            new.source_ip,
            new.user_agent,
            now,
            seq,
            new.replay_of
        ],
    )?;
    tx.execute(
        "UPDATE bins SET request_count = request_count + 1, last_activity_at = ?2 WHERE id = ?1",
        params![new.bin.id, now],
    )?;
    tx.commit().map_err(AppError::from)?;
    Ok((id, seq, now))
}

pub fn list_requests(
    conn: &Connection,
    bin_id: &str,
    after: Option<i64>,
    limit: i64,
    method: Option<&str>,
    q: Option<&str>,
) -> Result<Vec<RequestSummary>, AppError> {
    let limit = limit.clamp(1, 200);
    let mut sql = format!(
        "SELECT {SUMMARY_COLS} FROM requests WHERE bin_id = ?1"
    );
    if after.is_some() {
        sql.push_str(" AND seq > ?2");
    }
    if method.is_some() {
        sql.push_str(format!(" AND method = ?{}", if after.is_some() { 3 } else { 2 }).as_str());
    }
    if q.is_some() {
        let n = 2 + after.is_some() as i64 + method.is_some() as i64;
        sql.push_str(format!(" AND (path LIKE ?{n} OR headers LIKE ?{n} OR body LIKE ?{n})").as_str());
    }
    sql.push_str(" ORDER BY seq DESC LIMIT ");
    sql.push_str(&limit.to_string());

    let mut stmt = conn.prepare(&sql)?;
    let mut params_vec: Vec<Box<dyn rusqlite::types::ToSql>> =
        vec![Box::new(bin_id.to_string())];
    if let Some(a) = after {
        params_vec.push(Box::new(a));
    }
    if let Some(m) = method {
        params_vec.push(Box::new(m.to_string()));
    }
    if let Some(q) = q {
        params_vec.push(Box::new(format!("%{}%", q.replace('%', "").replace('_', ""))));
    }
    let refs: Vec<&dyn rusqlite::types::ToSql> = params_vec.iter().map(|b| b.as_ref()).collect();
    let rows = stmt
        .query_map(refs.as_slice(), summary_from_row)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn count_requests(conn: &Connection, bin_id: &str) -> Result<u64, AppError> {
    Ok(conn.query_row(
        "SELECT COUNT(*) FROM requests WHERE bin_id = ?1",
        [bin_id],
        |r| r.get::<_, i64>(0),
    )? as u64)
}

pub fn get_request_full(conn: &Connection, id: &str) -> Result<CapturedRequest, AppError> {
    let row = conn
        .query_row(
            &format!(
                "SELECT {SUMMARY_COLS}, query, headers, body, body_encoding, declared_size, user_agent
                 FROM requests WHERE id = ?1"
            ),
            [id],
            |r| {
                let summary = summary_from_row(r)?;
                let query_str: String = r.get(11)?;
                let headers_str: String = r.get(12)?;
                let body = body_bytes(r, 13)?;
                let encoding_str: String = r.get(14)?;
                let _declared: Option<i64> = r.get(15)?;
                let _ua: Option<String> = r.get(16)?;
                Ok((summary, query_str, headers_str, body, encoding_str))
            },
        )
        .map_err(|_| AppError::not_found("request not found"))?;

    let (summary, query_str, headers_str, body, encoding_str) = row;
    let encoding = match encoding_str.as_str() {
        "base64" => BodyEncoding::Base64,
        "none" => BodyEncoding::None,
        _ => BodyEncoding::Utf8,
    };
    let query: serde_json::Value =
        serde_json::from_str(&query_str).unwrap_or_else(|_| serde_json::json!({}));
    let headers: serde_json::Value =
        serde_json::from_str(&headers_str).unwrap_or_else(|_| serde_json::json!({}));

    let (body_text, body_base64): (Option<String>, Option<String>) = match encoding {
        BodyEncoding::Utf8 => (Some(String::from_utf8_lossy(&body).to_string()), None),
        BodyEncoding::Base64 => (None, Some(base64_encode(&body))),
        BodyEncoding::None => (None, None),
    };

    // Parsed variants computed at read time from the raw bytes.
    let content_type = summary.content_type.clone().unwrap_or_default();
    let ct_lower = content_type.to_ascii_lowercase();
    let parsed_json = if encoding == BodyEncoding::Utf8
        && (ct_lower.contains("json") || ct_lower.contains("+json"))
    {
        std::str::from_utf8(&body)
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok())
            .unwrap_or(serde_json::Value::Null)
    } else {
        serde_json::Value::Null
    };
    let parsed_form: Option<serde_json::Value> = if encoding == BodyEncoding::Utf8
        && ct_lower.contains("application/x-www-form-urlencoded")
    {
        let text = String::from_utf8_lossy(&body).to_string();
        let mut map = serde_json::Map::new();
        for pair in text.split('&') {
            if pair.is_empty() {
                continue;
            }
            let mut parts = pair.splitn(2, '=');
            let k = url_decode(parts.next().unwrap_or(""));
            let v = url_decode(parts.next().unwrap_or(""));
            map.entry(k)
                .or_insert_with(|| serde_json::Value::Array(vec![]))
                .as_array_mut()
                .map(|a| a.push(serde_json::Value::String(v)));
        }
        Some(serde_json::Value::Object(map))
    } else {
        None
    };

    Ok(CapturedRequest {
        id: summary.id,
        bin_id: summary.bin_id,
        method: summary.method,
        path: summary.path,
        content_type: summary.content_type,
        size_bytes: summary.size_bytes,
        body_truncated: summary.body_truncated,
        source_ip: summary.source_ip,
        received_at: summary.received_at,
        seq: summary.seq,
        replay_of: summary.replay_of,
        query,
        headers,
        body_encoding: encoding,
        body_text,
        body_base64,
        parsed_json,
        parsed_form,
    })
}

pub fn delete_request(conn: &Connection, id: &str) -> Result<(), AppError> {
    let bin_id: String = conn
        .query_row("SELECT bin_id FROM requests WHERE id = ?1", [id], |r| r.get(0))
        .map_err(|_| AppError::not_found("request not found"))?;
    conn.execute("DELETE FROM requests WHERE id = ?1", [id])?;
    conn.execute(
        "UPDATE bins SET request_count = MAX(request_count - 1, 0) WHERE id = ?1",
        [bin_id],
    )?;
    Ok(())
}

fn url_decode(s: &str) -> String {
    percent_encoding::percent_decode_str(&s.replace('+', " "))
        .decode_utf8_lossy()
        .to_string()
}

pub fn base64_encode(data: &[u8]) -> String {
    const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(TABLE[(n >> 18) as usize & 63] as char);
        out.push(TABLE[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { TABLE[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[n as usize & 63] as char } else { '=' });
    }
    out
}

pub fn base64_decode(s: &str) -> Option<Vec<u8>> {
    const INVALID: u8 = 255;
    fn val(c: u8) -> u8 {
        match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => INVALID,
        }
    }
    let clean: Vec<u8> = s.bytes().filter(|b| !b" \n\r\t".contains(b)).collect();
    let mut out = Vec::with_capacity(clean.len() / 4 * 3);
    for chunk in clean.chunks(4) {
        if chunk.len() < 2 {
            return None;
        }
        let v0 = val(chunk[0]);
        let v1 = val(chunk[1]);
        if v0 == INVALID || v1 == INVALID {
            return None;
        }
        out.push((v0 << 2) | (v1 >> 4));
        if chunk.len() > 2 && chunk[2] != b'=' {
            let v2 = val(chunk[2]);
            if v2 == INVALID {
                return None;
            }
            out.push(((v1 & 0x0f) << 4) | (v2 >> 2));
            if chunk.len() > 3 && chunk[3] != b'=' {
                let v3 = val(chunk[3]);
                if v3 == INVALID {
                    return None;
                }
                out.push(((v2 & 0x03) << 6) | v3);
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    //! Store-level tests: in-memory SQLite, real migrations, no network, no port.
    //! These exercise the behaviours the HTTP smoke test observed end-to-end:
    //! bin creation + validation, capture sequencing, cursor listing, full
    //! request detail, replay provenance, retention/clear/delete and the
    //! not-found paths.
    use super::*;
    use rusqlite::Connection;

    fn db() -> Connection {
        let conn = Connection::open_in_memory().expect("open in-memory sqlite");
        crate::db::migrate(&conn).expect("apply migrations");
        conn
    }

    fn make_bin(conn: &mut Connection) -> Bin {
        insert_bin(
            conn,
            Some("audit bin".to_string()),
            3600,
            500,
            None,
            "http://localhost:8112",
        )
        .expect("insert bin")
    }

    fn capture<'a>(bin: &'a Bin, path: &str, body: &str, replay_of: Option<String>) -> NewRequest<'a> {
        NewRequest {
            bin,
            method: "POST".to_string(),
            path: path.to_string(),
            query_json: serde_json::json!({}),
            headers_json: serde_json::json!({"content-type": "application/json"}),
            body: Some(body.as_bytes().to_vec()),
            body_encoding: BodyEncoding::Utf8,
            content_type: Some("application/json".to_string()),
            body_truncated: false,
            declared_size: Some(body.len() as i64),
            source_ip: Some("127.0.0.1".to_string()),
            user_agent: Some("audit-test".to_string()),
            replay_of,
        }
    }

    #[test]
    fn insert_bin_creates_a_slug_and_capture_url() {
        let mut conn = db();
        let bin = make_bin(&mut conn);
        assert!(!bin.slug.is_empty(), "slug must be generated");
        assert!(bin.slug.len() >= 8, "slug must be unguessable, got {}", bin.slug);
        let url = bin.capture_url.expect("capture_url must be populated");
        assert!(url.ends_with(&bin.slug), "capture_url must end with the slug: {url}");
        assert_eq!(bin.request_count, 0);
        assert_eq!(bin.ttl_seconds, 3600);
        assert_eq!(bin.max_requests, 500);
        assert!(!bin.is_locked);
    }

    #[test]
    fn insert_bin_rejects_out_of_range_ttl() {
        let mut conn = db();
        for bad in [0_i64, 59, 604_801] {
            let err = insert_bin(&mut conn, None, bad, 500, None, "http://localhost:8112")
                .expect_err("ttl out of range must be rejected");
            assert!(
                matches!(err, AppError::Validation { .. }),
                "expected Validation error for ttl {bad}, got {err:?}"
            );
        }
    }

    #[test]
    fn insert_bin_rejects_out_of_range_max_requests() {
        let mut conn = db();
        for bad in [0_i64, 5001] {
            let err = insert_bin(&mut conn, None, 3600, bad, None, "http://localhost:8112")
                .expect_err("max_requests out of range must be rejected");
            assert!(matches!(err, AppError::Validation { .. }));
        }
    }

    #[test]
    fn captures_get_sequential_seq_and_increment_the_bin_counter() {
        let mut conn = db();
        let bin = make_bin(&mut conn);
        let (id1, seq1, _) = insert_request(&mut conn, &capture(&bin, "/", "{\"a\":1}", None)).unwrap();
        let (_id2, seq2, _) = insert_request(&mut conn, &capture(&bin, "/sub", "{\"b\":2}", None)).unwrap();
        assert_eq!(seq1, 1);
        assert_eq!(seq2, 2);
        let stored = get_bin(&conn, &bin.slug).unwrap();
        assert_eq!(stored.request_count, 2, "bin.request_count must track captures");
        assert!(stored.last_activity_at.is_some());
        // the returned id resolves to the stored request
        let full = get_request_full(&conn, &id1).unwrap();
        assert_eq!(full.seq, 1);
    }

    #[test]
    fn list_requests_is_ordered_and_honours_the_cursor() {
        let mut conn = db();
        let bin = make_bin(&mut conn);
        for p in ["/one", "/two", "/three"] {
            insert_request(&mut conn, &capture(&bin, p, "{}", None)).unwrap();
        }
        let all = list_requests(&conn, &bin.id, None, 50, None, None).unwrap();
        assert_eq!(all.len(), 3);
        assert_eq!(
            all.iter().map(|r| r.seq).collect::<Vec<_>>(),
            vec![3, 2, 1],
            "the list is newest-first (descending seq), matching the live API response"
        );
        // cursor: only rows after seq 2
        let after = list_requests(&conn, &bin.id, Some(2), 50, None, None).unwrap();
        assert_eq!(after.len(), 1);
        assert_eq!(after[0].seq, 3);
        // limit is honoured
        let limited = list_requests(&conn, &bin.id, None, 2, None, None).unwrap();
        assert_eq!(limited.len(), 2);
    }

    #[test]
    fn get_request_full_returns_headers_and_body() {
        let mut conn = db();
        let bin = make_bin(&mut conn);
        let body = "{\"event\":\"invoice.paid\"}";
        let (id, _, _) = insert_request(&mut conn, &capture(&bin, "/hook-ish", body, None)).unwrap();
        let full = get_request_full(&conn, &id).unwrap();
        assert_eq!(full.method, "POST");
        assert_eq!(full.path, "/hook-ish");
        assert_eq!(full.size_bytes, body.len() as i64);
        assert_eq!(full.headers["content-type"], "application/json");
        let stored_text = full.body_text.as_deref().expect("body text must be stored");
        assert_eq!(stored_text, body);
    }

    #[test]
    fn replay_records_its_provenance() {
        let mut conn = db();
        let bin = make_bin(&mut conn);
        let (origin_id, _, _) = insert_request(&mut conn, &capture(&bin, "/", "{\"x\":1}", None)).unwrap();
        let (replay_id, _, _) = insert_request(
            &mut conn,
            &capture(&bin, "/__replay/whatever", "{\"x\":1}", Some(origin_id.clone())),
        )
        .unwrap();
        let replayed = get_request_full(&conn, &replay_id).unwrap();
        assert_eq!(replayed.replay_of.as_deref(), Some(origin_id.as_str()));
        let original = get_request_full(&conn, &origin_id).unwrap();
        assert!(original.replay_of.is_none(), "the original capture is not a replay");
    }

    #[test]
    fn clear_bin_removes_captures_but_keeps_the_bin() {
        let mut conn = db();
        let bin = make_bin(&mut conn);
        insert_request(&mut conn, &capture(&bin, "/", "{}", None)).unwrap();
        let removed = clear_bin(&mut conn, &bin.slug).unwrap();
        assert_eq!(removed, 1);
        assert_eq!(list_requests(&conn, &bin.id, None, 50, None, None).unwrap().len(), 0);
        let stored = get_bin(&conn, &bin.slug).unwrap();
        assert_eq!(stored.request_count, 0, "clear must reset the counter");
    }

    #[test]
    fn delete_bin_removes_it() {
        let mut conn = db();
        let bin = make_bin(&mut conn);
        delete_bin(&mut conn, &bin.slug).unwrap();
        let err = get_bin(&conn, &bin.slug).expect_err("deleted bin must be gone");
        assert!(matches!(err, AppError::NotFound { .. }), "got {err:?}");
    }

    #[test]
    fn unknown_bin_and_unknown_request_are_not_found() {
        let conn = db();
        assert!(matches!(
            get_bin(&conn, "does-not-exist").expect_err("unknown slug"),
            AppError::NotFound { .. }
        ));
        assert!(matches!(
            get_request_full(&conn, "no-such-request").expect_err("unknown request"),
            AppError::NotFound { .. }
        ));
    }

    #[test]
    fn expired_bins_are_reported_as_expired() {
        let mut conn = db();
        let mut bin = make_bin(&mut conn);
        bin.expires_at = Some("2000-01-01T00:00:00.000Z".to_string());
        assert!(is_bin_expired(&bin), "a past expires_at must read as expired");
        bin.expires_at = Some("2999-01-01T00:00:00.000Z".to_string());
        assert!(!is_bin_expired(&bin), "a future expires_at must not read as expired");
        bin.expires_at = None;
        assert!(!is_bin_expired(&bin), "a bin without expires_at is not expired");
    }

    #[test]
    fn base64_round_trips_binary_payloads() {
        let raw: Vec<u8> = (0u16..=255).map(|b| b as u8).collect();
        let encoded = base64_encode(&raw);
        let decoded = base64_decode(&encoded).expect("decode must succeed");
        assert_eq!(decoded, raw, "encode→decode must be lossless");
        assert!(base64_decode("!!!not base64!!!").is_none(), "invalid input must return None");
    }
}
