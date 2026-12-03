//! Serveur HTTP local pour les tests des clients de paroles.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread::JoinHandle;

/// Répond à tour de rôle avec `(statut, corps)`, puis s'arrête. Renvoie l'adresse
/// de base et un fil qui rend, une fois fini, la première ligne de chaque requête.
pub fn serve(responses: Vec<(u16, String)>) -> (String, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("port local");
    let base = format!("http://{}", listener.local_addr().expect("adresse"));
    let handle = std::thread::spawn(move || {
        let mut seen = Vec::new();
        for (status, body) in responses {
            let Ok((mut conn, _)) = listener.accept() else {
                break;
            };
            let mut buf = [0u8; 4096];
            let n = conn.read(&mut buf).unwrap_or(0);
            let request = String::from_utf8_lossy(&buf[..n]);
            seen.push(request.lines().next().unwrap_or("").to_owned());
            let reply = format!(
                "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = conn.write_all(reply.as_bytes());
        }
        seen
    });
    (base, handle)
}
