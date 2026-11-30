//! Checagem de `insert_part` + `expand_block_entity_parts` para `backpacks_lite`.

use std::collections::BTreeMap;

const MOD_ID: &str = "backpacks_lite";

#[derive(Debug, PartialEq, Eq)]
pub struct PartCheck {
    pub refused: Vec<String>,
    pub blocks: BTreeMap<String, Vec<String>>,
}

pub fn check_block_parts(source: &str) -> PartCheck {
    let source = strip_comments(source);
    let mut table: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut refused = Vec::new();

    for (block, part) in explicit_block_parts(&source) {
        insert(&mut table, &mut refused, &block, &part);
    }
    for (blocks, part) in block_entity_parts(&source) {
        for block in blocks {
            insert(&mut table, &mut refused, &block, &part);
        }
    }

    PartCheck {
        refused,
        blocks: table,
    }
}

fn insert(
    table: &mut BTreeMap<String, Vec<String>>,
    refused: &mut Vec<String>,
    id: &str,
    part: &str,
) {
    let list = table.entry(id.to_string()).or_default();
    if list.iter().any(|other| other == part) {
        refused.push(format!(
            "{part} is attached to {id} twice, by {MOD_ID} and {MOD_ID}"
        ));
        return;
    }
    list.push(part.to_string());
}

fn block_entity_parts(source: &str) -> Vec<(Vec<String>, String)> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = find_call(source, "block_entity_part", from) {
        let inside = paren_inside(source, at);
        let part = type_name(last_arg(inside).unwrap_or(""));
        let blocks = nearest_blocks_before(source, at)
            .into_iter()
            .map(qualify_owned)
            .collect();
        out.push((blocks, part));
        from = at + 1;
    }
    out
}

fn explicit_block_parts(source: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = find_call(source, "block_part", from) {
        let inside = paren_inside(source, at);
        let mut args = split_args(inside);
        if args.len() >= 2 {
            let part = type_name(args.pop().unwrap_or(""));
            let target = args.join(",");
            if let Some(block) = block_id(source, target.trim()) {
                out.push((block, part));
            }
        }
        from = at + 1;
    }
    out
}

fn block_id(source: &str, expr: &str) -> Option<String> {
    if let Some(id) = quoted_block_key(expr) {
        return Some(qualify_key(id));
    }
    let name = expr.trim();
    if !is_ident(name) {
        return None;
    }
    let needle = format!("let {name} =");
    let mut found = None;
    let mut from = 0;
    while let Some(at) = source[from..].find(&needle) {
        let abs = from + at;
        let after = &source[abs + needle.len()..];
        found = quoted_block_key(after);
        from = abs + needle.len();
    }
    found.map(qualify_key)
}

fn quoted_block_key(text: &str) -> Option<&str> {
    let key = text.find("block_key(")?;
    let inside = paren_inside(text, key);
    first_string(inside)
}

fn nearest_blocks_before(source: &str, before: usize) -> Vec<&str> {
    let head = &source[..before];
    let Some(at) = head.rfind(".blocks(") else {
        return Vec::new();
    };
    strings_in(paren_inside(head, at))
}

fn qualify_owned(id: &str) -> String {
    if id.contains(':') {
        id.to_string()
    } else {
        format!("{MOD_ID}:{id}")
    }
}

fn qualify_key(id: &str) -> String {
    if id.contains(':') {
        id.to_string()
    } else {
        format!("minecraft:{id}")
    }
}

fn type_name(ident: &str) -> String {
    let ident = ident
        .trim()
        .trim_matches(|c: char| c == '&' || c.is_whitespace());
    if ident.contains("::") {
        ident.to_string()
    } else {
        format!("{MOD_ID}::{ident}")
    }
}

fn find_call(source: &str, name: &str, from: usize) -> Option<usize> {
    let mut from = from;
    while let Some(at) = source[from..].find(name) {
        let abs = from + at;
        let boundary = abs == 0
            || !source[..abs]
                .chars()
                .next_back()
                .is_some_and(|c| c == '_' || c.is_ascii_alphanumeric());
        let after = abs + name.len();
        if boundary && source[after..].trim_start().starts_with('(') {
            return Some(abs);
        }
        from = abs + name.len();
    }
    None
}

fn paren_inside(source: &str, call_at: usize) -> &str {
    let Some(rel) = source[call_at..].find('(') else {
        return "";
    };
    let open = call_at + rel;
    let mut depth = 0;
    for (offset, ch) in source[open..].char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return &source[open + 1..open + offset];
                }
            }
            _ => {}
        }
    }
    ""
}

fn split_args(inside: &str) -> Vec<&str> {
    let mut args = Vec::new();
    let mut start = 0;
    let mut depth = 0;
    let mut in_string = false;
    for (index, ch) in inside.char_indices() {
        if in_string {
            if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            ',' if depth == 0 => {
                args.push(inside[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    let tail = inside[start..].trim();
    if !tail.is_empty() {
        args.push(tail);
    }
    args
}

fn last_arg(inside: &str) -> Option<&str> {
    split_args(inside).pop()
}

fn first_string(text: &str) -> Option<&str> {
    strings_in(text).into_iter().next()
}

fn strings_in(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'"' {
            let start = index + 1;
            index = start;
            while index < bytes.len() && bytes[index] != b'"' {
                if bytes[index] == b'\\' {
                    index += 1;
                }
                index += 1;
            }
            if index <= bytes.len() {
                out.push(&text[start..index.min(bytes.len())]);
            }
            index += 1;
        } else {
            index += 1;
        }
    }
    out
}

fn is_ident(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) if first == '_' || first.is_ascii_alphabetic() => {}
        _ => return false,
    }
    chars.all(|c| c == '_' || c.is_ascii_alphanumeric())
}

fn strip_comments(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut chars = source.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '/' if chars.peek() == Some(&'/') => {
                chars.next();
                out.push(' ');
                out.push(' ');
                for next in chars.by_ref() {
                    if next == '\n' {
                        out.push('\n');
                        break;
                    }
                    out.push(' ');
                }
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                out.push(' ');
                out.push(' ');
                while let Some(next) = chars.next() {
                    if next == '*' && chars.peek() == Some(&'/') {
                        chars.next();
                        out.push(' ');
                        out.push(' ');
                        break;
                    }
                    out.push(if next == '\n' { '\n' } else { ' ' });
                }
            }
            '"' => {
                out.push('"');
                while let Some(next) = chars.next() {
                    out.push(next);
                    if next == '\\' {
                        if let Some(escaped) = chars.next() {
                            out.push(escaped);
                        }
                    } else if next == '"' {
                        break;
                    }
                }
            }
            _ => out.push(ch),
        }
    }
    out
}
