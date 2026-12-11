//! Lectura y escritura de líneas en una sesión TCP.

use std::io;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};

use crate::ui::LogEntry;

/// Tamaño máximo de una línea de entrada, en bytes. Cualquier comando
/// cabe de sobra; el límite evita que un cliente reserve memoria sin
/// control enviando una línea sin fin.
const MAX_LINE_BYTES: usize = 512;

/// Lee una línea con `\n` o `\r\n`. `None` = cliente desconectado.
/// Una línea mayor que `MAX_LINE_BYTES` se descarta y la sesión termina
/// con `InvalidData`.
pub(super) async fn read_line(reader: &mut BufReader<OwnedReadHalf>) -> io::Result<Option<String>> {
    let mut buf: Vec<u8> = Vec::new();
    let mut seen = false;
    loop {
        let available = reader.fill_buf().await?;
        if available.is_empty() {
            return if seen {
                Ok(Some(decode(&buf)))
            } else {
                Ok(None)
            };
        }
        seen = true;
        if let Some(pos) = available.iter().position(|&b| b == b'\n') {
            let room = MAX_LINE_BYTES.saturating_sub(buf.len());
            if pos > room {
                reader.consume(pos + 1);
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "línea demasiado larga",
                ));
            }
            buf.extend_from_slice(&available[..pos]);
            reader.consume(pos + 1);
            return Ok(Some(decode(&buf)));
        }
        let room = MAX_LINE_BYTES.saturating_sub(buf.len());
        let len = available.len();
        let take = len.min(room);
        buf.extend_from_slice(&available[..take]);
        let overflow = len > take;
        reader.consume(len);
        if overflow {
            discard_line(reader).await?;
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "línea demasiado larga",
            ));
        }
    }
}

/// Tira lo que quede de la línea actual tras pasarse del límite.
async fn discard_line(reader: &mut BufReader<OwnedReadHalf>) -> io::Result<()> {
    loop {
        let available = reader.fill_buf().await?;
        if available.is_empty() {
            return Ok(());
        }
        if let Some(pos) = available.iter().position(|&b| b == b'\n') {
            reader.consume(pos + 1);
            return Ok(());
        }
        let len = available.len();
        reader.consume(len);
    }
}

/// Convierte los bytes ya leídos a texto sin el salto de línea final.
fn decode(buf: &[u8]) -> String {
    let text = String::from_utf8_lossy(buf);
    text.trim_end_matches(['\r', '\n']).to_string()
}

/// Envía una línea de texto con terminación CRLF.
pub(super) async fn send(writer: &mut OwnedWriteHalf, text: &str) -> io::Result<()> {
    for line in text.lines() {
        writer.write_all(line.as_bytes()).await?;
        writer.write_all(b"\r\n").await?;
    }
    writer.flush().await
}

/// Envía la crónica de un comando, línea a línea.
pub(super) async fn write_lines(writer: &mut OwnedWriteHalf, lines: &[LogEntry]) -> io::Result<()> {
    for entry in lines {
        writer.write_all(entry.text.as_bytes()).await?;
        writer.write_all(b"\r\n").await?;
    }
    writer.flush().await
}
