use crate::models::{PronunciationRule, SanitizePreview, VoiceSettings};

/// Cleans AI-generated Markdown, ANSI codes, fenced code blocks, and URLs into natural speech
/// and splits it into low-latency streaming sentences.
pub fn sanitize_for_speech(raw: &str, settings: &VoiceSettings) -> SanitizePreview {
    let mut text = strip_ansi_codes(raw);
    let mut code_blocks_stripped = 0usize;
    let mut urls_stripped = 0usize;

    // 1. Handle fenced code blocks (```lang ... ```)
    if settings.strip_code_blocks {
        let (cleaned, count) = strip_fenced_code_blocks(
            &text,
            settings.announce_code_blocks,
            &settings.language,
        );
        text = cleaned;
        code_blocks_stripped = count;
    }

    // 2. Replace markdown links [label](url) -> label
    text = replace_markdown_links(&text);

    // 3. Strip raw URLs
    if settings.strip_urls {
        let (cleaned, count) = strip_raw_urls(&text, &settings.language);
        text = cleaned;
        urls_stripped = count;
    }

    // 4. Clean inline markdown formatting (headings, bold, italic, backticks, bullets, blockquotes)
    text = strip_markdown_syntax(&text);

    // 5. Apply custom pronunciation rules
    text = apply_pronunciation_rules(&text, &settings.pronunciation_rules);

    // 6. Collapse whitespace
    text = collapse_whitespace(&text);

    // 7. Enforce max spoken characters on a sentence/word boundary
    let mut truncated = false;
    if settings.max_spoken_chars > 0 && text.chars().count() > settings.max_spoken_chars {
        truncated = true;
        let cut: String = text.chars().take(settings.max_spoken_chars).collect();
        let trimmed = cut
            .rsplit_once(|c: char| c == '.' || c == '!' || c == '?' || c.is_whitespace())
            .map(|(left, _)| left.trim())
            .unwrap_or(cut.trim());
        text = format!("{}…", trimmed);
    }

    let sentences = if text.is_empty() {
        Vec::new()
    } else if settings.stream_sentences {
        split_into_sentences(&text)
    } else {
        vec![text.clone()]
    };

    SanitizePreview {
        spoken_text: text,
        sentences,
        code_blocks_stripped,
        urls_stripped,
        truncated,
    }
}

/// Removes ANSI terminal color/cursor escape sequences.
pub fn strip_ansi_codes(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if let Some(&'[') = chars.peek() {
                chars.next();
                while let Some(next_c) = chars.next() {
                    if next_c.is_ascii_alphabetic() {
                        break;
                    }
                }
                continue;
            }
        }
        out.push(c);
    }
    out
}

fn strip_fenced_code_blocks(input: &str, announce: bool, lang: &str) -> (String, usize) {
    let mut out = String::with_capacity(input.len());
    let mut in_fence = false;
    let mut fence_lang = String::new();
    let mut count = 0usize;

    for line in input.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            if !in_fence {
                in_fence = true;
                fence_lang = trimmed
                    .trim_start_matches('`')
                    .trim_start_matches('~')
                    .trim()
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_string();
            } else {
                in_fence = false;
                count += 1;
                if announce {
                    let note = if lang == "tr" {
                        if fence_lang.is_empty() {
                            "Kod bloğu atlandı."
                        } else {
                            // Owned formatting below
                            ""
                        }
                    } else if fence_lang.is_empty() {
                        "Code snippet omitted."
                    } else {
                        ""
                    };
                    if !note.is_empty() {
                        out.push_str(note);
                        out.push(' ');
                    } else if lang == "tr" {
                        out.push_str(&format!("{} kod bloğu atlandı. ", fence_lang));
                    } else {
                        out.push_str(&format!("{} code snippet omitted. ", fence_lang));
                    }
                }
                fence_lang.clear();
            }
            continue;
        }
        if !in_fence {
            out.push_str(line);
            out.push('\n');
        }
    }

    // Handle unclosed code fence gracefully
    if in_fence {
        count += 1;
    }

    (out, count)
}

fn replace_markdown_links(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'[' {
            if let Some(close_bracket) = input[i + 1..].find(']') {
                let mid = i + 1 + close_bracket;
                if mid + 1 < bytes.len() && bytes[mid + 1] == b'(' {
                    if let Some(close_paren) = input[mid + 2..].find(')') {
                        let label = &input[i + 1..mid];
                        out.push_str(label);
                        i = mid + 2 + close_paren + 1;
                        continue;
                    }
                }
            }
        }
        if let Some(ch) = input[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    out
}

fn strip_raw_urls(input: &str, lang: &str) -> (String, usize) {
    let mut count = 0usize;
    let mut out = Vec::new();
    let placeholder = if lang == "tr" { "bağlantı" } else { "link" };

    for token in input.split_whitespace() {
        let lower = token.to_ascii_lowercase();
        if lower.starts_with("http://")
            || lower.starts_with("https://")
            || lower.starts_with("file:///")
        {
            count += 1;
            // Preserve trailing sentence punctuation if attached to URL
            let punct = token
                .chars()
                .last()
                .filter(|c| matches!(c, '.' | ',' | '!' | '?' | ';' | ':'));
            if let Some(p) = punct {
                out.push(format!("{}{}", placeholder, p));
            } else {
                out.push(placeholder.to_string());
            }
        } else {
            out.push(token.to_string());
        }
    }

    (out.join(" "), count)
}

fn strip_markdown_syntax(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for line in input.lines() {
        let mut l = line.trim();
        // Skip markdown horizontal rules & table dividers
        if l.len() >= 3
            && l.chars()
                .all(|c| c == '-' || c == '=' || c == '*' || c == '|' || c == ':' || c == ' ')
        {
            continue;
        }
        // Strip heading markers, blockquotes, list bullets
        l = l.trim_start_matches('#').trim_start();
        l = l.trim_start_matches('>').trim_start();
        if l.starts_with("- ") || l.starts_with("* ") || l.starts_with("+ ") {
            l = &l[2..];
        }
        if l.starts_with("[ ] ") || l.starts_with("[x] ") || l.starts_with("[X] ") {
            l = &l[4..];
        }

        let cleaned_line = l
            .replace("**", "")
            .replace("__", "")
            .replace("~~", "")
            .replace('`', "")
            .replace('|', ", ");

        if !cleaned_line.trim().is_empty() {
            out.push_str(cleaned_line.trim());
            // Add pause at end of heading/bullet line if it has no terminal punctuation
            let last = cleaned_line.trim().chars().last().unwrap_or(' ');
            if !matches!(last, '.' | '!' | '?' | ':' | ';' | ',') {
                out.push('.');
            }
            out.push(' ');
        }
    }
    out
}

fn apply_pronunciation_rules(input: &str, rules: &[PronunciationRule]) -> String {
    let mut current = input.to_string();
    for rule in rules {
        let pat = rule.pattern.trim();
        if pat.is_empty() {
            continue;
        }
        current = replace_word_bounded(&current, pat, &rule.replacement, rule.case_sensitive);
    }
    current
}

fn replace_word_bounded(
    text: &str,
    pattern: &str,
    replacement: &str,
    case_sensitive: bool,
) -> String {
    let mut result = String::with_capacity(text.len());
    let haystack_cmp = if case_sensitive {
        text.to_string()
    } else {
        text.to_lowercase()
    };
    let needle_cmp = if case_sensitive {
        pattern.to_string()
    } else {
        pattern.to_lowercase()
    };

    if needle_cmp.is_empty() || haystack_cmp.len() != text.len() {
        // Fallback safely for multi-byte case folding edge cases
        return if case_sensitive {
            text.replace(pattern, replacement)
        } else {
            text.to_string()
        };
    }

    let mut pos = 0;
    while let Some(rel_idx) = haystack_cmp[pos..].find(&needle_cmp) {
        let start = pos + rel_idx;
        let end = start + needle_cmp.len();

        let left_ok = start == 0
            || !text[..start]
                .chars()
                .next_back()
                .map(|c| c.is_alphanumeric())
                .unwrap_or(false);
        let right_ok = end == text.len()
            || !text[end..]
                .chars()
                .next()
                .map(|c| c.is_alphanumeric())
                .unwrap_or(false);

        if left_ok && right_ok {
            result.push_str(&text[pos..start]);
            result.push_str(replacement);
            pos = end;
        } else {
            result.push_str(&text[pos..end]);
            pos = end;
        }
    }
    result.push_str(&text[pos..]);
    result
}

fn collapse_whitespace(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Splits text into speakable sentences without breaking on decimals/versions (`v1.0.0`) or file extensions (`main.rs`).
pub fn split_into_sentences(text: &str) -> Vec<String> {
    let mut sentences = Vec::new();
    let mut buf = String::new();
    let chars: Vec<char> = text.chars().collect();
    let len = chars.len();

    for i in 0..len {
        let c = chars[i];
        buf.push(c);

        let is_terminator = matches!(c, '.' | '!' | '?');
        if !is_terminator {
            continue;
        }

        let prev = if i > 0 { Some(chars[i - 1]) } else { None };
        let next = if i + 1 < len { Some(chars[i + 1]) } else { None };

        // Do not split inside numbers/versions (`1.2.3`) or filenames (`app.ts`)
        if c == '.' {
            if let (Some(p), Some(n)) = (prev, next) {
                if !n.is_whitespace() && (p.is_alphanumeric() || n.is_alphanumeric()) {
                    continue;
                }
            }
            // Skip common short abbreviations like "e.g." or "Dr."
            let trimmed = buf.trim();
            if trimmed.ends_with("e.g.")
                || trimmed.ends_with("i.e.")
                || trimmed.ends_with("vs.")
                || trimmed.ends_with("Dr.")
                || trimmed.ends_with("Mr.")
                || trimmed.ends_with("Ms.")
            {
                continue;
            }
        }

        if next.is_none() || next.map(|n| n.is_whitespace()).unwrap_or(false) {
            let candidate = buf.trim().to_string();
            if !candidate.is_empty() {
                sentences.push(candidate);
            }
            buf.clear();
        }
    }

    let tail = buf.trim().to_string();
    if !tail.is_empty() {
        sentences.push(tail);
    }

    sentences
}

/// Stateful incremental sentence buffer for real-time streaming from piped AI CLI output.
#[derive(Default)]
pub struct StreamingSentenceBuffer {
    buffer: String,
}

impl StreamingSentenceBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Pushes a raw text chunk and yields any complete sentences immediately.
    pub fn push_chunk(&mut self, chunk: &str) -> Vec<String> {
        self.buffer.push_str(chunk);
        let mut ready = Vec::new();

        loop {
            // Find earliest sentence boundary followed by whitespace or newline
            let mut split_at = None;
            let chars: Vec<(usize, char)> = self.buffer.char_indices().collect();
            for idx in 0..chars.len() {
                let (byte_pos, ch) = chars[idx];
                if matches!(ch, '.' | '!' | '?') {
                    if idx + 1 < chars.len() && chars[idx + 1].1.is_whitespace() {
                        // Avoid breaking version numbers or filenames
                        let prev_alnum = idx > 0 && chars[idx - 1].1.is_alphanumeric();
                        let next_is_nl = chars[idx + 1].1 == '\n';
                        if ch != '.' || next_is_nl || prev_alnum {
                            split_at = Some(byte_pos + ch.len_utf8());
                            break;
                        }
                    }
                } else if ch == '\n' && self.buffer[..byte_pos].trim().len() >= 24 {
                    split_at = Some(byte_pos + 1);
                    break;
                }
            }

            match split_at {
                Some(end) => {
                    let piece = self.buffer[..end].trim().to_string();
                    self.buffer = self.buffer[end..].trim_start().to_string();
                    if !piece.is_empty() {
                        ready.push(piece);
                    }
                }
                None => break,
            }
        }

        ready
    }

    /// Flushes any remaining partial sentence when the stream closes.
    pub fn flush(&mut self) -> Option<String> {
        let rest = self.buffer.trim().to_string();
        self.buffer.clear();
        if rest.is_empty() {
            None
        } else {
            Some(rest)
        }
    }
}
