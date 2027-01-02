//! Fail-closed boundary until the line-oriented formatting passes can
//! preserve arbitrary pipe-template spans. This guard is not a formatter.

use super::FormatError;

const MAX_DEPTH: usize = 32;
const MAX_COMMENTS: usize = 128;

pub(super) fn reject(source: &str) -> Result<(), FormatError> {
    if !source.contains("@|") && !source.contains("@@") {
        return Ok(());
    }
    let mut at = 0;
    scan_code(source.as_bytes(), &mut at, 0, false).map_err(|offset| {
        let line = 1 + source.as_bytes()[..offset].iter().filter(|&&b| b == b'\n').count();
        FormatError::new(line, "E_PIPE_TEMPLATE_FORMAT_UNSUPPORTED: refusing to rewrite a pipe template or an ambiguous lexical boundary")
    })
}

fn starts(source: &[u8], at: usize, token: &[u8]) -> bool {
    source.get(at..).is_some_and(|tail| tail.starts_with(token))
}

fn skip_quote(source: &[u8], at: &mut usize, quote: u8) -> Result<(), usize> {
    let start = *at;
    *at += 1;
    while let Some(&b) = source.get(*at) {
        *at += 1;
        if b == b'\\' {
            if *at == source.len() {
                return Err(start);
            }
            *at += 1;
        } else if b == quote {
            return Ok(());
        }
    }
    Err(start)
}

fn skip_comment(source: &[u8], at: &mut usize) -> Result<(), usize> {
    let start = *at;
    let mut depth = 1;
    *at += 2;
    while *at < source.len() {
        if starts(source, *at, b"/*") {
            if depth == MAX_COMMENTS {
                return Err(start);
            }
            depth += 1;
            *at += 2;
        } else if starts(source, *at, b"*/") {
            depth -= 1;
            *at += 2;
            if depth == 0 {
                return Ok(());
            }
        } else {
            *at += 1;
        }
    }
    Err(start)
}

fn scan_backtick(source: &[u8], at: &mut usize, depth: usize) -> Result<(), usize> {
    let start = *at;
    if depth > MAX_DEPTH {
        return Err(start);
    }
    *at += 1;
    while let Some(&b) = source.get(*at) {
        if b == b'\\' {
            if source.len() - *at < 2 {
                return Err(start);
            }
            *at += 2;
        } else if b == 0x60 {
            *at += 1;
            return Ok(());
        } else if starts(source, *at, b"${") {
            *at += 2;
            scan_code(source, at, depth + 1, true)?;
        } else {
            *at += 1;
        }
    }
    Err(start)
}

fn scan_code(source: &[u8], at: &mut usize, depth: usize, hole: bool) -> Result<(), usize> {
    if depth > MAX_DEPTH {
        return Err(*at);
    }
    let mut braces = if hole { 1 } else { 0 };
    while let Some(&b) = source.get(*at) {
        if starts(source, *at, b"@|") || starts(source, *at, b"@@") {
            return Err(*at);
        }
        if starts(source, *at, b"//") {
            *at += 2;
            while source
                .get(*at)
                .is_some_and(|b| !matches!(*b, b'\r' | b'\n'))
            {
                *at += 1;
            }
        } else if starts(source, *at, b"/*") {
            skip_comment(source, at)?;
        } else if b == b'"' || b == b'\'' {
            skip_quote(source, at, b)?;
        } else if b == 0x60 {
            scan_backtick(source, at, depth + 1)?;
        } else if b == b'|' {
            // Raw quote fences are context-sensitive. With a potential new
            // introducer elsewhere in this file, refuse ambiguous boundaries.
            let start = *at;
            while source.get(*at) == Some(&b'|') {
                *at += 1;
            }
            if source
                .get(*at)
                .is_some_and(|b| matches!(*b, b'"' | b'\'' | 0x60))
            {
                return Err(start);
            }
        } else if hole && b == b'{' {
            if braces == 256 {
                return Err(*at);
            }
            braces += 1;
            *at += 1;
        } else if hole && b == b'}' {
            braces -= 1;
            *at += 1;
            if braces == 0 {
                return Ok(());
            }
        } else {
            *at += 1;
        }
    }
    if hole { Err(*at) } else { Ok(()) }
}
