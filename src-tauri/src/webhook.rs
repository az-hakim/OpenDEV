//! Local webhook capture listener bound to `127.0.0.1`.

use std::time::Duration;

use devpanel_core::{
    parse_webhook_request, AppDatabase, WebhookParseError, WebhookParseOutcome, WebhookStatus,
    MAX_BODY_BYTES, MAX_HEADER_BYTES,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Mutex;

/// Owns the optional webhook listener task.
#[derive(Default)]
pub struct WebhookReceiver {
    running: Mutex<Option<Running>>,
}

struct Running {
    port: u16,
    task: tokio::task::JoinHandle<()>,
}

impl WebhookReceiver {
    /// Create a stopped receiver.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Bind `127.0.0.1:<port>` and start capturing. Already running returns the current status.
    pub async fn start(&self, db: AppDatabase, port: u16) -> Result<WebhookStatus, String> {
        if port != 0 && port < 1024 {
            return Err("choose a port between 1024 and 65535".to_string());
        }
        let mut guard = self.running.lock().await;
        if let Some(running) = guard.as_ref() {
            return Ok(status(running.port));
        }

        let listener = TcpListener::bind(("127.0.0.1", port))
            .await
            .map_err(|error| format!("cannot bind 127.0.0.1:{port}: {error}"))?;
        let port = listener
            .local_addr()
            .map_err(|error| format!("cannot read listener port: {error}"))?
            .port();
        let task = tokio::spawn(async move {
            loop {
                match listener.accept().await {
                    Ok((socket, _)) => {
                        let db = db.clone();
                        tokio::spawn(async move { handle_connection(socket, db).await });
                    }
                    Err(_) => tokio::time::sleep(Duration::from_millis(50)).await,
                }
            }
        });
        *guard = Some(Running { port, task });
        Ok(status(port))
    }

    /// Stop accepting requests and close the socket.
    pub async fn stop(&self) -> WebhookStatus {
        if let Some(running) = self.running.lock().await.take() {
            running.task.abort();
        }
        status(0)
    }

    /// Current listener state.
    pub async fn status(&self) -> WebhookStatus {
        let guard = self.running.lock().await;
        status(guard.as_ref().map_or(0, |running| running.port))
    }
}

fn status(port: u16) -> WebhookStatus {
    WebhookStatus {
        listening: port != 0,
        port,
        url: if port == 0 {
            String::new()
        } else {
            format!("http://127.0.0.1:{port}")
        },
    }
}

async fn handle_connection(mut socket: TcpStream, db: AppDatabase) {
    let mut buffer = Vec::new();
    let mut chunk = [0_u8; 8192];

    loop {
        match parse_webhook_request(&buffer) {
            Ok(WebhookParseOutcome::Complete(request)) => {
                let stored = tokio::task::spawn_blocking(move || {
                    db.insert_webhook_request(
                        &request.method,
                        &request.path,
                        &request.headers,
                        &request.body,
                    )
                })
                .await;
                let (status, message) = match stored {
                    Ok(Ok(_)) => ("202 Accepted", "captured"),
                    Ok(Err(error)) => {
                        tracing::warn!(%error, "failed to store webhook request");
                        ("500 Internal Server Error", "storage failed")
                    }
                    Err(error) => {
                        tracing::warn!(%error, "webhook storage task failed");
                        ("500 Internal Server Error", "storage failed")
                    }
                };
                respond(&mut socket, status, message).await;
                return;
            }
            Ok(WebhookParseOutcome::NeedMore) => {}
            Err(WebhookParseError::TooLarge) => {
                respond(&mut socket, "413 Payload Too Large", "request too large").await;
                return;
            }
            Err(WebhookParseError::ChunkedNotSupported) => {
                respond(
                    &mut socket,
                    "411 Length Required",
                    "send Content-Length instead of chunked encoding",
                )
                .await;
                return;
            }
            Err(WebhookParseError::Malformed) => {
                respond(&mut socket, "400 Bad Request", "malformed request").await;
                return;
            }
        }

        if buffer.len() > MAX_HEADER_BYTES + MAX_BODY_BYTES {
            respond(&mut socket, "413 Payload Too Large", "request too large").await;
            return;
        }

        match tokio::time::timeout(Duration::from_secs(10), socket.read(&mut chunk)).await {
            Ok(Ok(0)) | Err(_) => return,
            Ok(Ok(read)) => buffer.extend_from_slice(&chunk[..read]),
            Ok(Err(_)) => return,
        }
    }
}

async fn respond(socket: &mut TcpStream, status: &str, message: &str) {
    let body = format!("{message}\n");
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = socket.write_all(response.as_bytes()).await;
    let _ = socket.shutdown().await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn captures_a_request_and_answers_202() {
        let db = AppDatabase::open_in_memory().expect("db");
        let receiver = WebhookReceiver::new();
        let status = receiver.start(db.clone(), 0).await.expect("start listener");
        assert!(status.listening);

        let mut stream = TcpStream::connect(("127.0.0.1", status.port))
            .await
            .expect("connect");
        stream
            .write_all(b"POST /hooks/test HTTP/1.1\r\nContent-Type: application/json\r\nContent-Length: 7\r\n\r\n{\"a\":1}")
            .await
            .expect("write request");
        let mut response = String::new();
        stream
            .read_to_string(&mut response)
            .await
            .expect("read response");
        assert!(response.starts_with("HTTP/1.1 202 Accepted"), "{response}");

        let stored = db.list_webhook_requests(10).expect("list");
        assert_eq!(stored.len(), 1);
        assert_eq!(stored[0].method, "POST");
        assert_eq!(stored[0].path, "/hooks/test");
        assert_eq!(stored[0].body, "{\"a\":1}");

        receiver.stop().await;
        assert!(!receiver.status().await.listening);
    }

    #[tokio::test]
    async fn rejects_malformed_requests_without_storing() {
        let db = AppDatabase::open_in_memory().expect("db");
        let receiver = WebhookReceiver::new();
        let status = receiver.start(db.clone(), 0).await.expect("start listener");

        let mut stream = TcpStream::connect(("127.0.0.1", status.port))
            .await
            .expect("connect");
        stream
            .write_all(b"GET / HTTP/1.1\r\nBadHeader\r\n\r\n")
            .await
            .expect("write request");
        let mut response = String::new();
        stream
            .read_to_string(&mut response)
            .await
            .expect("read response");
        assert!(response.starts_with("HTTP/1.1 400"), "{response}");
        assert!(db.list_webhook_requests(10).expect("list").is_empty());
        receiver.stop().await;
    }
}
