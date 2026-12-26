//! Code with colors, and with a link at every name that has a page.

use crate::syntax::{keep, pieces, Loc, TokenKind};

/// A name in some code, and what is known about it.
#[derive(Clone, Default)]
pub struct Spot {
    pub place: Loc,
    pub length: usize,
    pub class: &'static str,
    pub href: Option<String>,
    pub title: String,
}

pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The HTML for every line of a program.
pub fn paint(code: &str, spots: &[Spot]) -> Vec<String> {
    let lines: Vec<Vec<char>> = code.split('\n').map(|l| l.chars().collect()).collect();
    // Which style each character has. Names are painted over the texts they stand in.
    let mut styles = vec![Spot::default()];
    let mut painted: Vec<Vec<usize>> = lines.iter().map(|l| vec![0; l.len()]).collect();
    let mut brush = |spot: Spot, mut length: usize| {
        styles.push(spot);
        let at = styles.last().unwrap().place;
        let (mut line, mut i) = (at.line as usize - 1, 0);
        let mut col = 1;
        while i < lines[line].len() && col < at.col {
            col += lines[line][i].len_utf16() as u32;
            i += 1;
        }
        while length > 0 && line < lines.len() {
            if i < lines[line].len() {
                painted[line][i] = styles.len() - 1;
                i += 1;
            } else {
                (line, i) = (line + 1, 0);
            }
            length -= 1;
        }
    };
    for (place, text, kind) in pieces(keep(code.into())) {
        let class = match kind {
            // What comes out is worth more than other comments.
            None if text.starts_with("# =>") => "r",
            None if text.starts_with("# error") => "e",
            None => "c",
            Some(TokenKind::Keyword) => "k",
            Some(TokenKind::Type) => "t",
            Some(TokenKind::Text | TokenKind::Html | TokenKind::Bytes) => "s",
            Some(TokenKind::Number) => "n",
            _ => "",
        };
        brush(Spot { place, class, ..Spot::default() }, text.chars().count());
    }
    for s in spots { brush(s.clone(), s.length) }

    let mut out = vec![];
    for (line, paint) in lines.iter().zip(&painted) {
        let mut html = String::new();
        let mut i = 0;
        while i < line.len() {
            let end = (i..line.len()).find(|j| paint[*j] != paint[i]).unwrap_or(line.len());
            let text = escape(&line[i..end].iter().collect::<String>());
            let s = &styles[paint[i]];
            let title = if s.title.is_empty() { String::new() } else { format!(" title=\"{}\"", escape(&s.title).replace('\n', "&#10;")) };
            html += &match &s.href {
                Some(href) => format!("<a class=\"{}\" href=\"{}\"{title}>{text}</a>", s.class, escape(href)),
                None if s.class.is_empty() && title.is_empty() => text,
                None => format!("<span class=\"{}\"{title}>{text}</span>", s.class),
            };
            i = end;
        }
        out.push(html);
    }
    out
}
