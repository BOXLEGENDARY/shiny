use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

use crate::commands::{STACK_SIZE, decompile_no_io, default_encode_key};

const MAX_REQUEST_BODY: usize = 64 * 1024 * 1024;

/// Small synchronous HTTP/1.1 server for the local decompiler API.
/// Each connection is isolated on a standard-library thread; no async runtime
/// or web framework is required.
pub fn serve(port: u16, luau: bool) -> Result<(), std::io::Error> {
    let listener = TcpListener::bind(("0.0.0.0", port))?;
    eprintln!("Listening on {}", listener.local_addr()?);
    for connection in listener.incoming() {
        match connection {
            Ok(stream) => {
                std::thread::Builder::new()
                    .name("shiny-http".into())
                    .stack_size(STACK_SIZE)
                    .spawn(move || {
                        if let Err(error) = handle_connection(stream, luau) {
                            eprintln!("HTTP connection error: {error}");
                        }
                    })?;
            }
            Err(error) => eprintln!("HTTP accept error: {error}"),
        }
    }
    Ok(())
}

fn handle_connection(mut stream: TcpStream, luau_enabled: bool) -> Result<(), std::io::Error> {
    stream.set_read_timeout(Some(Duration::from_secs(15)))?;
    stream.set_write_timeout(Some(Duration::from_secs(30)))?;
    let mut request = Vec::with_capacity(4096);
    let mut buffer = [0u8; 4096];
    let header_end = loop {
        if let Some(pos) = find_header_end(&request) { break pos; }
        if request.len() >= 32 * 1024 { return respond(&mut stream, 431, "Request Header Fields Too Large", "request headers too large"); }
        let read = stream.read(&mut buffer)?;
        if read == 0 { return Ok(()); }
        request.extend_from_slice(&buffer[..read]);
    };

    // Owned copy: the request buffer keeps growing while the body is read.
    let header_text = std::str::from_utf8(&request[..header_end])
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidData, "non-UTF8 HTTP headers"))?
        .to_owned();
    let mut lines = header_text.split("\r\n");
    let request_line = lines.next().unwrap_or_default();
    let mut request_parts = request_line.split_whitespace();
    let method = request_parts.next().unwrap_or_default();
    let target = request_parts.next().unwrap_or_default();
    if request_parts.next().is_none() {
        return respond(&mut stream, 400, "Bad Request", "invalid request line");
    }

    let mut content_length = 0usize;
    let mut expects_continue = false;
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                content_length = match value.trim().parse::<usize>() {
                    Ok(value) => value,
                    Err(_) => return respond(&mut stream, 400, "Bad Request", "invalid content-length"),
                };
            }
            if name.eq_ignore_ascii_case("expect") && value.trim().eq_ignore_ascii_case("100-continue") {
                expects_continue = true;
            }
            if name.eq_ignore_ascii_case("transfer-encoding") && value.trim().eq_ignore_ascii_case("chunked") {
                return respond(&mut stream, 501, "Not Implemented", "chunked request bodies are not supported");
            }
        }
    }
    if content_length > MAX_REQUEST_BODY {
        return respond(&mut stream, 413, "Payload Too Large", "request body exceeds 64 MiB limit");
    }

    let body_start = header_end + 4;
    // clients such as curl wait for this before sending a large body
    if expects_continue && request.len() - body_start < content_length {
        stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n")?;
    }
    while request.len() - body_start < content_length {
        let read = stream.read(&mut buffer)?;
        if read == 0 { return respond(&mut stream, 400, "Bad Request", "incomplete request body"); }
        request.extend_from_slice(&buffer[..read]);
    }
    let body = &request[body_start..body_start + content_length];

    match (method, target.split('?').next().unwrap_or(target)) {
        ("GET", "/") => respond(&mut stream, 200, "OK", "yep web-server is on"),
        ("POST", "/luau/decompile") if luau_enabled => {
            let encode_key = parse_encode_key(target).unwrap_or(default_encode_key());
            let output = decompile_no_io(body.to_vec(), encode_key);
            respond(&mut stream, 200, "OK", &output)
        }
        ("POST", "/luau/decompile") => respond(&mut stream, 404, "Not Found", "Luau route is disabled"),
        _ => respond(&mut stream, 404, "Not Found", "route not found"),
    }
}

fn find_header_end(bytes: &[u8]) -> Option<usize> {
    bytes.windows(4).position(|window| window == b"\r\n\r\n")
}

fn parse_encode_key(target: &str) -> Option<u8> {
    let query = target.split_once('?')?.1;
    query.split('&').find_map(|part| {
        let (name, value) = part.split_once('=')?;
        if name == "encode_key" { value.parse().ok() } else { None }
    })
}

fn respond(stream: &mut TcpStream, status: u16, reason: &str, body: &str) -> Result<(), std::io::Error> {
    let header = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.as_bytes().len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(body.as_bytes())?;
    stream.flush()
}


#[cfg(test)]
mod tests {
    use super::{find_header_end, parse_encode_key};

    #[test]
    fn locates_http_header_terminator() {
        assert_eq!(find_header_end(b"GET / HTTP/1.1\r\n\r\nbody"), Some(14));
        assert_eq!(find_header_end(b"GET / HTTP/1.1\r\n"), None);
    }

    #[test]
    fn parses_optional_encode_key() {
        assert_eq!(parse_encode_key("/luau/decompile?encode_key=12"), Some(12));
        assert_eq!(parse_encode_key("/luau/decompile"), None);
    }
}
