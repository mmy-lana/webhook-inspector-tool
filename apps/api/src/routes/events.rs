use crate::models::{RequestSummary, SseEvent};
use crate::state::{AppState, CaptureEvent};
use axum::{
    extract::{Path, State},
    http::{header, StatusCode},
    response::sse::{Event, KeepAlive, Sse},
};
use futures::stream::Stream;
use std::convert::Infallible;
use std::time::Duration;
use tokio::sync::broadcast::error::RecvError;

/// GET /api/events/:slug — SSE stream of live capture events for one bin.
pub async fn events(
    State(state): State<AppState>,
    Path(slug): Path<String>,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, (StatusCode, axum::Json<serde_json::Value>)> {
    // 404 (envelope) for unknown bins before opening the stream.
    {
        let conn = state.db.lock().await;
        if crate::store::get_bin(&conn, &slug).is_err() {
            return Err((
                StatusCode::NOT_FOUND,
                axum::Json(serde_json::json!({
                    "success": false,
                    "data": null,
                    "error": { "code": "not_found", "message": "bin not found" },
                    "meta": {}
                })),
            ));
        }
    }

    let mut rx = state.hub.sender(&slug).await.subscribe();

    let stream = futures::stream::unfold(
        (rx, slug.clone(), state.clone(), false),
        |(mut rx, slug, state, mut resync_sent)| async move {
            loop {
                match rx.recv().await {
                    Ok(event) => {
                        let (event_type, data) = match event {
                            CaptureEvent::Capture { summary, .. } => {
                                let summary: RequestSummary = summary;
                                (
                                    "capture",
                                    serde_json::to_string(&SseEvent::Capture {
                                        bin_id: summary.bin_id.clone(),
                                        request: summary,
                                    })
                                    .unwrap_or_default(),
                                )
                            }
                            CaptureEvent::BinCleared { .. } => {
                                ("bin-cleared", serde_json::to_string(&SseEvent::BinCleared { bin_id: slug.clone() }).unwrap_or_default())
                            }
                            CaptureEvent::BinExpired { .. } => {
                                ("bin-expired", serde_json::to_string(&SseEvent::BinExpired { bin_id: slug.clone() }).unwrap_or_default())
                            }
                        };
                        let frame = Event::default().event(event_type).data(data);
                        return Some((
                            Ok::<Event, Infallible>(frame),
                            (rx, slug, state, resync_sent),
                        ));
                    }
                    Err(RecvError::Lagged(_)) => {
                        // Missed frames: send a resync event; the client
                        // refetches from the last seen seq cursor.
                        if !resync_sent {
                            resync_sent = true;
                            let latest: Option<i64> = {
                                let conn = state.db.lock().await;
                                conn.query_row(
                                    "SELECT MAX(seq) FROM requests r JOIN bins b ON b.id = r.bin_id WHERE b.slug = ?1",
                                    [&slug],
                                    |r| r.get::<_, Option<i64>>(0),
                                )
                                .ok()
                                .flatten()
                            };
                            let frame = Event::default()
                                .event("resync")
                                .data(serde_json::json!({ "cursor": latest.unwrap_or(0) }).to_string());
                            return Some((Ok(frame), (rx, slug, state, resync_sent)));
                        }
                    }
                    Err(RecvError::Closed) => {
                        return None;
                    }
                }
            }
        },
    );

    Ok(Sse::new(stream)
        .keep_alive(
            KeepAlive::new()
                .interval(Duration::from_secs(30))
                .text("ping"),
        ))
}

/// GET /api/events — SSE stream across all bins (dashboard view).
pub async fn events_all(State(state): State<AppState>) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    // Subscribe to a synthetic "all" channel; the hub creates it on demand and
    // publish() fans out to per-slug channels, so we mirror publishes here by
    // subscribing to every existing slug channel plus newly created ones via a
    // global sender.
    let mut rx = state.hub.sender("__all__").await.subscribe();
    let stream = futures::stream::unfold(rx, |mut rx| async move {
        loop {
            match rx.recv().await {
                Ok(event) => {
                    let (event_type, data) = match event {
                        CaptureEvent::Capture { slug, summary } => (
                            "capture",
                            serde_json::to_string(&serde_json::json!({
                                "type": "capture",
                                "binId": summary.bin_id,
                                "slug": slug,
                                "request": summary
                            }))
                            .unwrap_or_default(),
                        ),
                        CaptureEvent::BinCleared { slug } => (
                            "bin-cleared",
                            serde_json::json!({ "type": "bin-cleared", "slug": slug }).to_string(),
                        ),
                        CaptureEvent::BinExpired { slug } => (
                            "bin-expired",
                            serde_json::json!({ "type": "bin-expired", "slug": slug }).to_string(),
                        ),
                    };
                    return Some((
                        Ok::<Event, Infallible>(Event::default().event(event_type).data(data)),
                        rx,
                    ));
                }
                Err(RecvError::Lagged(_)) => continue,
                Err(RecvError::Closed) => return None,
            }
        }
    });
    Sse::new(stream).keep_alive(
        axum::response::sse::KeepAlive::new()
            .interval(Duration::from_secs(30))
            .text("ping"),
    )
}

pub fn sse_headers(resp: &mut axum::response::Response) {
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, "no-cache".parse().unwrap());
}
