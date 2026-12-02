use crate::error::{JbHttpError, Result};
use crate::model::{
    Header, HttpResponse, RequestBody, ResolvedRequest, WsAction, WsDirection, WsTranscriptEntry,
};
use futures_util::{SinkExt, StreamExt};
use std::time::{Duration, Instant};
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::{HeaderName, HeaderValue};
use tokio_tungstenite::tungstenite::Message;

/// Execute a JetBrains `WEBSOCKET` request (`===` message frames & `=== wait-for-server`).
pub async fn execute_websocket(
    resolved: &ResolvedRequest,
    read_timeout: Duration,
) -> Result<HttpResponse> {
    let started = Instant::now();
    let mut ws_req = resolved
        .url
        .as_str()
        .into_client_request()
        .map_err(|e| JbHttpError::WebSocket(format!("Invalid WebSocket URL '{}': {e}", resolved.url)))?;

    for h in &resolved.headers {
        if let (Ok(name), Ok(val)) = (
            HeaderName::from_bytes(h.name.as_bytes()),
            HeaderValue::from_str(&h.value),
        ) {
            ws_req.headers_mut().append(name, val);
        }
    }

    let (mut ws_stream, http_resp) = timeout(read_timeout, tokio_tungstenite::connect_async(ws_req))
        .await
        .map_err(|_| JbHttpError::WebSocket("WebSocket connection timed out".to_string()))?
        .map_err(|e| JbHttpError::WebSocket(format!("WebSocket handshake failed: {e}")))?;

    let status = http_resp.status().as_u16();
    let status_text = http_resp
        .status()
        .canonical_reason()
        .unwrap_or("Switching Protocols")
        .to_string();
    let headers: Vec<Header> = http_resp
        .headers()
        .iter()
        .map(|(k, v)| Header {
            name: k.as_str().to_string(),
            value: v.to_str().unwrap_or("").to_string(),
        })
        .collect();

    let actions = match &resolved.body {
        RequestBody::WebSocket(a) => a.clone(),
        RequestBody::Text(t) if !t.trim().is_empty() => vec![WsAction::Send(t.clone())],
        _ => Vec::new(),
    };

    let mut transcript: Vec<WsTranscriptEntry> = Vec::new();
    let mut received_texts: Vec<String> = Vec::new();

    for action in actions {
        match action {
            WsAction::Send(msg) => {
                ws_stream
                    .send(Message::Text(msg.clone().into()))
                    .await
                    .map_err(|e| JbHttpError::WebSocket(format!("Failed to send WS frame: {e}")))?;
                transcript.push(WsTranscriptEntry {
                    direction: WsDirection::Sent,
                    message: msg,
                });
            }
            WsAction::WaitForServer => {
                let next_msg = timeout(read_timeout, ws_stream.next()).await;
                match next_msg {
                    Ok(Some(Ok(Message::Text(txt)))) => {
                        let s = txt.to_string();
                        received_texts.push(s.clone());
                        transcript.push(WsTranscriptEntry {
                            direction: WsDirection::Received,
                            message: s,
                        });
                    }
                    Ok(Some(Ok(Message::Binary(bin)))) => {
                        let s = String::from_utf8_lossy(&bin).into_owned();
                        received_texts.push(s.clone());
                        transcript.push(WsTranscriptEntry {
                            direction: WsDirection::Received,
                            message: s,
                        });
                    }
                    Ok(Some(Ok(Message::Close(_)))) | Ok(None) => break,
                    Ok(Some(Ok(_))) => {}
                    Ok(Some(Err(e))) => {
                        return Err(JbHttpError::WebSocket(format!(
                            "WebSocket receive error: {e}"
                        )));
                    }
                    Err(_) => {
                        return Err(JbHttpError::WebSocket(
                            "Timed out waiting for WebSocket server message".to_string(),
                        ));
                    }
                }
            }
        }
    }

    let _ = ws_stream.close(None).await;

    let body = if received_texts.len() == 1 {
        received_texts[0].clone()
    } else if !received_texts.is_empty() {
        received_texts.join("\n")
    } else {
        transcript
            .iter()
            .map(|e| {
                let arrow = match e.direction {
                    WsDirection::Sent => ">>>",
                    WsDirection::Received => "<<<",
                };
                format!("{arrow} {}", e.message)
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let body_bytes = body.as_bytes().to_vec();

    Ok(HttpResponse {
        status,
        status_text,
        version: "WebSocket".to_string(),
        headers,
        body,
        body_bytes,
        content_type: Some("text/plain".to_string()),
        charset: Some("utf-8".to_string()),
        duration_ms: started.elapsed().as_millis(),
        ws_messages: transcript,
    })
}
