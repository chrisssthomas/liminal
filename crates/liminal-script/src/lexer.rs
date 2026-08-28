use std::fmt;

pub(crate) const MAX_SOURCE_BYTES: usize = 65_536;
const MAX_TOKENS: usize = 4_096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Span {
    pub(crate) line: usize,
    pub(crate) column: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TokenKind {
    Identifier(String),
    Integer(i64),
    Pipe,
    LeftParen,
    RightParen,
    LeftBracket,
    RightBracket,
    Comma,
    Equal,
    EqualEqual,
    Percent,
    Semicolon,
    Newline,
    Eof,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Token {
    pub(crate) kind: TokenKind,
    pub(crate) span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PulseScriptError {
    pub message: String,
    pub line: usize,
    pub column: usize,
}

impl PulseScriptError {
    pub(crate) fn at(span: Span, message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            line: span.line,
            column: span.column,
        }
    }
}

impl fmt::Display for PulseScriptError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "PulseScript {}:{}: {}",
            self.line, self.column, self.message
        )
    }
}

impl std::error::Error for PulseScriptError {}

pub(crate) fn lex(source: &str) -> Result<Vec<Token>, PulseScriptError> {
    if source.len() > MAX_SOURCE_BYTES {
        return Err(PulseScriptError::at(
            Span { line: 1, column: 1 },
            format!("source exceeds the {MAX_SOURCE_BYTES}-byte limit"),
        ));
    }
    let chars = source.chars().collect::<Vec<_>>();
    let mut tokens = Vec::new();
    let mut index = 0;
    let mut line = 1;
    let mut column = 1;
    while index < chars.len() {
        let span = Span { line, column };
        match chars[index] {
            ' ' | '\t' | '\r' => {
                index += 1;
                column += 1;
            }
            '\n' => {
                tokens.push(Token {
                    kind: TokenKind::Newline,
                    span,
                });
                index += 1;
                line += 1;
                column = 1;
            }
            '#' => {
                while index < chars.len() && chars[index] != '\n' {
                    index += 1;
                    column += 1;
                }
            }
            '/' if chars.get(index + 1) == Some(&'/') => {
                while index < chars.len() && chars[index] != '\n' {
                    index += 1;
                    column += 1;
                }
            }
            '|' if chars.get(index + 1) == Some(&'>') => {
                tokens.push(Token {
                    kind: TokenKind::Pipe,
                    span,
                });
                index += 2;
                column += 2;
            }
            '=' if chars.get(index + 1) == Some(&'=') => {
                tokens.push(Token {
                    kind: TokenKind::EqualEqual,
                    span,
                });
                index += 2;
                column += 2;
            }
            '(' | ')' | '[' | ']' | ',' | '=' | '%' | ';' => {
                let kind = match chars[index] {
                    '(' => TokenKind::LeftParen,
                    ')' => TokenKind::RightParen,
                    '[' => TokenKind::LeftBracket,
                    ']' => TokenKind::RightBracket,
                    ',' => TokenKind::Comma,
                    '=' => TokenKind::Equal,
                    '%' => TokenKind::Percent,
                    ';' => TokenKind::Semicolon,
                    _ => unreachable!(),
                };
                tokens.push(Token { kind, span });
                index += 1;
                column += 1;
            }
            '-' if chars
                .get(index + 1)
                .is_some_and(|character| character.is_ascii_digit()) =>
            {
                let start = index;
                index += 1;
                column += 1;
                while index < chars.len() && chars[index].is_ascii_digit() {
                    index += 1;
                    column += 1;
                }
                push_integer(&chars[start..index], span, &mut tokens)?;
            }
            character if character.is_ascii_digit() => {
                let start = index;
                while index < chars.len() && chars[index].is_ascii_digit() {
                    index += 1;
                    column += 1;
                }
                push_integer(&chars[start..index], span, &mut tokens)?;
            }
            character if character.is_ascii_alphabetic() || character == '_' => {
                let start = index;
                while index < chars.len()
                    && (chars[index].is_ascii_alphanumeric() || chars[index] == '_')
                {
                    index += 1;
                    column += 1;
                }
                tokens.push(Token {
                    kind: TokenKind::Identifier(chars[start..index].iter().collect()),
                    span,
                });
            }
            character => {
                return Err(PulseScriptError::at(
                    span,
                    format!("unexpected character `{character}`"),
                ));
            }
        }
        if tokens.len() > MAX_TOKENS {
            return Err(PulseScriptError::at(
                span,
                format!("token budget exceeds {MAX_TOKENS}"),
            ));
        }
    }
    tokens.push(Token {
        kind: TokenKind::Eof,
        span: Span { line, column },
    });
    Ok(tokens)
}

fn push_integer(
    chars: &[char],
    span: Span,
    tokens: &mut Vec<Token>,
) -> Result<(), PulseScriptError> {
    let text = chars.iter().collect::<String>();
    let value = text
        .parse::<i64>()
        .map_err(|_| PulseScriptError::at(span, "integer is outside the signed 64-bit range"))?;
    tokens.push(Token {
        kind: TokenKind::Integer(value),
        span,
    });
    Ok(())
}
