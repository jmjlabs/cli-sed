use std::io::{self, BufRead, Write};

use regex::Regex;

#[derive(Debug, Clone)]
pub enum Address {
    All,
    Line(u64),
    Range(u64, u64),
    Pattern(Regex),
}

impl Address {
    pub fn matches(&self, line_no: u64, text: &str) -> bool {
        match self {
            Address::All => true,
            Address::Line(n) => line_no == *n,
            Address::Range(start, end) => line_no >= *start && line_no <= *end,
            Address::Pattern(re) => re.is_match(text),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Command {
    Substitute {
        address: Address,
        pattern: Regex,
        replacement: String,
        global: bool,
    },
    Print {
        address: Address,
    },
    Delete {
        address: Address,
    },
}

/// Parses sed expressions such as `s/old/new/g`, `2,4p`, `/error/d`, or `3d`.
pub fn parse_script(expr: &str) -> Result<Command, String> {
    let trimmed = expr.trim();
    if trimmed.is_empty() {
        return Err("empty sed expression".to_string());
    }

    // Direct substitution: s/pattern/replacement/[g]
    if let Some(rest) = trimmed.strip_prefix('s') {
        return parse_substitute(Address::All, rest);
    }

    // Pattern-addressed command: /regex/d, /regex/p, /regex/s/...
    if let Some(rest) = trimmed.strip_prefix('/') {
        let end = rest.find('/').ok_or("unterminated address regex '/'")?;
        let re = Regex::new(&rest[..end]).map_err(|e| format!("invalid address regex: {e}"))?;
        let cmd_str = rest[end + 1..].trim();
        return parse_command_with_addr(Address::Pattern(re), cmd_str);
    }

    // Numeric or range address: 2p, 2,5p, 3d, 2,4s/a/b/g
    let split_idx = trimmed
        .find(|c: char| !(c.is_ascii_digit() || c == ','))
        .unwrap_or(trimmed.len());
    let addr_part = &trimmed[..split_idx];
    let cmd_part = trimmed[split_idx..].trim();

    let address = if addr_part.is_empty() {
        Address::All
    } else if let Some((a, b)) = addr_part.split_once(',') {
        let start = a.parse::<u64>().map_err(|_| format!("invalid range start: {a}"))?;
        let end = b.parse::<u64>().map_err(|_| format!("invalid range end: {b}"))?;
        Address::Range(start, end)
    } else {
        let n = addr_part.parse::<u64>().map_err(|_| format!("invalid line number: {addr_part}"))?;
        Address::Line(n)
    };

    parse_command_with_addr(address, cmd_part)
}

fn parse_command_with_addr(address: Address, cmd: &str) -> Result<Command, String> {
    if cmd == "p" {
        Ok(Command::Print { address })
    } else if cmd == "d" {
        Ok(Command::Delete { address })
    } else if let Some(rest) = cmd.strip_prefix('s') {
        parse_substitute(address, rest)
    } else {
        Err(format!("unsupported sed command: '{cmd}'"))
    }
}

fn parse_substitute(address: Address, rest: &str) -> Result<Command, String> {
    let mut chars = rest.chars();
    let delim = chars.next().ok_or("missing delimiter after 's'")?;
    let body = &rest[delim.len_utf8()..];
    let parts: Vec<&str> = body.split(delim).collect();
    if parts.len() < 3 {
        return Err("substitution must be formatted as s/pattern/replacement/[flags]".to_string());
    }
    let pattern = Regex::new(parts[0]).map_err(|e| format!("invalid regex: {e}"))?;
    let replacement = parts[1].to_string();
    let global = parts[2].contains('g');
    Ok(Command::Substitute {
        address,
        pattern,
        replacement,
        global,
    })
}

pub fn run_sed<R: BufRead, W: Write>(
    mut reader: R,
    writer: &mut W,
    cmd: &Command,
    suppress_default: bool,
) -> io::Result<()> {
    let mut line = String::new();
    let mut line_no: u64 = 0;

    loop {
        line.clear();
        let n = reader.read_line(&mut line)?;
        if n == 0 {
            break;
        }
        line_no += 1;
        let text = line.trim_end_matches(&['\r', '\n'][..]);

        match cmd {
            Command::Substitute {
                address,
                pattern,
                replacement,
                global,
            } => {
                let output = if address.matches(line_no, text) {
                    if *global {
                        pattern.replace_all(text, replacement.as_str()).into_owned()
                    } else {
                        pattern.replace(text, replacement.as_str()).into_owned()
                    }
                } else {
                    text.to_string()
                };
                if !suppress_default {
                    writeln!(writer, "{output}")?;
                }
            }
            Command::Print { address } => {
                if address.matches(line_no, text) {
                    writeln!(writer, "{text}")?;
                }
                if !suppress_default {
                    writeln!(writer, "{text}")?;
                }
            }
            Command::Delete { address } => {
                if address.matches(line_no, text) {
                    continue;
                }
                if !suppress_default {
                    writeln!(writer, "{text}")?;
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn substitutes_globally_and_single() {
        let cmd = parse_script("s/foo/bar/g").unwrap();
        let mut out = Vec::new();
        run_sed(Cursor::new("foo and foo\n"), &mut out, &cmd, false).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "bar and bar\n");
    }

    #[test]
    fn prints_line_range_with_suppress_n() {
        let cmd = parse_script("2,3p").unwrap();
        let mut out = Vec::new();
        run_sed(Cursor::new("a\nb\nc\nd\n"), &mut out, &cmd, true).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "b\nc\n");
    }

    #[test]
    fn deletes_lines_matching_pattern() {
        let cmd = parse_script("/^#/d").unwrap();
        let mut out = Vec::new();
        run_sed(Cursor::new("# comment\nkeep=1\n"), &mut out, &cmd, false).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "keep=1\n");
    }
}
