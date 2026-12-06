use serde_json::Value;
use std::io::{self, BufRead, Write};

const MAX_BODY: usize = 16 * 1024 * 1024;

pub(crate) fn read(reader: &mut impl BufRead) -> io::Result<Option<Value>> {
    let mut length = None;
    let mut line = String::new();
    let mut total = 0;
    loop {
        line.clear();
        let read = reader.read_line(&mut line)?;
        if read == 0 && total == 0 {
            return Ok(None);
        }
        total += read;
        if read == 0 || total > 8192 {
            return Err(io::Error::other("incomplete or oversize protocol headers"));
        }
        if line == "\r\n" {
            break;
        }
        let (key, value) =
            line.split_once(':').ok_or_else(|| io::Error::other("invalid protocol header"))?;
        if key.eq_ignore_ascii_case("Content-Length") {
            if length.is_some() {
                return Err(io::Error::other("duplicate content length"));
            }
            length = value.trim().parse::<usize>().ok();
            if length.is_none_or(|n| n > MAX_BODY) {
                return Err(io::Error::other("invalid content length"));
            }
        }
    }
    let mut bytes = vec![0; length.ok_or_else(|| io::Error::other("missing content length"))?];
    reader.read_exact(&mut bytes)?;
    serde_json::from_slice(&bytes).map(Some).map_err(io::Error::other)
}

pub(crate) fn send(writer: &mut impl Write, value: Value) -> io::Result<()> {
    let bytes = serde_json::to_vec(&value)?;
    write!(writer, "Content-Length: {}\r\n\r\n", bytes.len())?;
    writer.write_all(&bytes)?;
    writer.flush()
}
