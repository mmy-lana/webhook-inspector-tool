use std::path::Path;
use rusqlite::Connection;

const MIGRATIONS: &[(&str, &str)] = &[(
    "0001_initial_schema",
    r#"
    CREATE TABLE IF NOT EXISTS bins (
      id            TEXT PRIMARY KEY,
      slug          TEXT NOT NULL UNIQUE,
      name          TEXT,
      created_at    TEXT NOT NULL,
      expires_at    TEXT,
      ttl_seconds   INTEGER NOT NULL DEFAULT 86400,
      max_requests  INTEGER NOT NULL DEFAULT 500,
      request_count INTEGER NOT NULL DEFAULT 0,
      is_locked     INTEGER NOT NULL DEFAULT 0,
      last_activity_at TEXT
    );

    CREATE TABLE IF NOT EXISTS requests (
      id            TEXT PRIMARY KEY,
      bin_id        TEXT NOT NULL REFERENCES bins(id) ON DELETE CASCADE,
      method        TEXT NOT NULL,
      path          TEXT NOT NULL,
      query         TEXT NOT NULL DEFAULT '{}',
      headers       TEXT NOT NULL DEFAULT '{}',
      body          BLOB,
      body_encoding TEXT NOT NULL DEFAULT 'utf8' CHECK (body_encoding IN ('utf8','base64','none')),
      content_type  TEXT,
      body_truncated INTEGER NOT NULL DEFAULT 0,
      declared_size INTEGER,
      size_bytes    INTEGER NOT NULL DEFAULT 0,
      source_ip     TEXT,
      user_agent    TEXT,
      received_at   TEXT NOT NULL,
      seq           INTEGER NOT NULL,
      replay_of     TEXT REFERENCES requests(id) ON DELETE SET NULL,
      created_at    TEXT NOT NULL
    );

    CREATE UNIQUE INDEX IF NOT EXISTS idx_requests_bin_seq
      ON requests (bin_id, seq);
    CREATE INDEX IF NOT EXISTS idx_requests_bin_received
      ON requests (bin_id, received_at DESC);
    CREATE INDEX IF NOT EXISTS idx_requests_method
      ON requests (bin_id, method);
    CREATE INDEX IF NOT EXISTS idx_requests_replay_of
      ON requests (replay_of) WHERE replay_of IS NOT NULL;
    CREATE INDEX IF NOT EXISTS idx_bins_expires
      ON bins (expires_at) WHERE expires_at IS NOT NULL;

    CREATE TABLE IF NOT EXISTS _migrations (
      id          INTEGER PRIMARY KEY,
      name        TEXT NOT NULL UNIQUE,
      applied_at  TEXT NOT NULL
    );
    "#,
)];

/// Resolve the on-disk SQLite path from a DATABASE_URL like
/// `file:local.db`, `sqlite:data/foo.db` or a bare relative path.
pub fn db_path_from_url(url: &str) -> String {
    let trimmed = url
        .trim()
        .trim_start_matches("file:")
        .trim_start_matches("sqlite:")
        .trim_start_matches("//");
    if trimmed.is_empty() {
        "local.db".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn open(config: &crate::state::AppConfig) -> Result<Connection, rusqlite::Error> {
    let path = db_path_from_url(&config.database_url);
    if let Some(parent) = Path::new(&path).parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).ok();
        }
    }
    let conn = Connection::open(&path)?;
    conn.execute_batch(
        "PRAGMA journal_mode=WAL;
         PRAGMA synchronous=NORMAL;
         PRAGMA foreign_keys=ON;
         PRAGMA busy_timeout=5000;",
    )?;
    Ok(conn)
}

/// Idempotent migration runner recorded in `_migrations`.
pub fn migrate(conn: &Connection) -> Result<(), rusqlite::Error> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS _migrations (
           id INTEGER PRIMARY KEY,
           name TEXT NOT NULL UNIQUE,
           applied_at TEXT NOT NULL
         );",
    )?;
    for (name, sql) in MIGRATIONS {
        let applied: bool = conn
            .query_row(
                "SELECT COUNT(*) FROM _migrations WHERE name = ?1",
                [name],
                |r| r.get::<_, i64>(0),
            )
            .map(|c| c > 0)?;
        if applied {
            continue;
        }
        conn.execute_batch(sql)?;
        conn.execute(
            "INSERT INTO _migrations (name, applied_at) VALUES (?1, ?2)",
            rusqlite::params![
                name,
                chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
            ],
        )?;
        tracing::info!(migration = name, "applied migration");
    }
    Ok(())
}

/// Optional demo seed on first boot (never in production).
pub fn seed_demo(conn: &Connection, public_base_url: &str) -> Result<(), rusqlite::Error> {
    let bins: i64 = conn.query_row("SELECT COUNT(*) FROM bins", [], |r| r.get(0))?;
    if bins > 0 {
        return Ok(());
    }
    let slug = format!("demo-inspector-{}", crate::services::slug::random_base62(4));
    let now = chrono::Utc::now();
    let created = now.to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    conn.execute(
        "INSERT INTO bins (id, slug, name, created_at, expires_at, ttl_seconds, max_requests, request_count, is_locked, last_activity_at)
         VALUES (?1, ?2, ?3, ?4, NULL, 86400, 500, 3, 0, ?5)",
        rusqlite::params![
            uuid::Uuid::new_v4().to_string(),
            slug,
            "Demo bin",
            created,
            created
        ],
    )?;
    let bin_id: String = conn.query_row("SELECT id FROM bins WHERE slug = ?1", [&slug], |r| r.get(0))?;

    let demo: Vec<(&str, &str, &str, &str, &str, &str)> = vec![
        (
            "POST",
            "/github/push",
            r#"{"action":"push","repository":{"full_name":"acme/widgets"},"commits":2}"#,
            r#"{"content-type":["application/json"],"x-github-event":["push"],"x-github-delivery":["72b1a0f0-1111-4b5c-8d9e-000000000001"],"user-agent":["GitHub-Hookshot/1a2b3c"]}"#,
            r#"{"ref":["refs/heads/main"]}"#,
            "application/json",
        ),
        (
            "POST",
            "/stripe/invoice",
            "amount_due=4200&currency=usd&status=paid",
            r#"{"content-type":["application/x-www-form-urlencoded"],"stripe-signature":["t=1700000000,v1=abc123"],"user-agent":["Stripe/1.0"]}"#,
            r#"{"invoice":["in_123"]}"#,
            "application/x-www-form-urlencoded",
        ),
        (
            "GET",
            "/health/ping",
            "",
            r#"{"user-agent":["curl/8.4.0"],"accept":["*/*"]}"#,
            r#"{"dry":["run"],"verbose":["1"]}"#,
            "",
        ),
    ];

    for (i, (method, path, body, headers, query, ct)) in demo.into_iter().enumerate() {
        let seq = (i + 1) as i64;
        let ts = (now - chrono::Duration::seconds(120 - (i as i64) * 30))
            .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let ct_val = if ct.is_empty() { None } else { Some(ct) };
        conn.execute(
            "INSERT INTO requests (id, bin_id, method, path, query, headers, body, body_encoding, content_type, body_truncated, declared_size, size_bytes, source_ip, user_agent, received_at, seq, replay_of, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'utf8', ?8, 0, NULL, ?9, '127.0.0.1', 'demo', ?10, ?11, NULL, ?10)",
            rusqlite::params![
                uuid::Uuid::new_v4().to_string(),
                bin_id,
                method,
                path,
                query,
                headers,
                body,
                ct_val,
                body.len() as i64,
                ts,
                seq
            ],
        )?;
    }
    let _ = public_base_url;
    tracing::info!(slug = %slug, "seeded demo bin with 3 requests");
    Ok(())
}
