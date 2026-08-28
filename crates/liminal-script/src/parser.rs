use std::collections::BTreeMap;

use crate::lexer::{PulseScriptError, Span, Token, TokenKind, lex};

const MAX_DEFINITIONS: usize = 64;
const MAX_ARGUMENTS: usize = 16;
const MAX_LIST_ITEMS: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Program {
    pub(crate) definitions: BTreeMap<String, Pipeline>,
    pub(crate) main: Pipeline,
}

pub(crate) type Pipeline = Vec<Invocation>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Invocation {
    pub(crate) name: String,
    pub(crate) arguments: BTreeMap<String, Value>,
    pub(crate) condition: Condition,
    pub(crate) span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Value {
    Integer(i64),
    Identifier(String),
    List(Vec<i64>),
    Choice {
        values: Vec<i64>,
        weights: Vec<u16>,
        seed_offset: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) enum Condition {
    #[default]
    Always,
    Every {
        period: u16,
        offset: u16,
    },
    Probability {
        probability_milli: u16,
        seed_offset: u64,
    },
}

pub(crate) fn parse(source: &str) -> Result<Program, PulseScriptError> {
    Parser::new(lex(source)?).program()
}

struct Parser {
    tokens: Vec<Token>,
    cursor: usize,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self { tokens, cursor: 0 }
    }

    fn program(mut self) -> Result<Program, PulseScriptError> {
        let mut definitions = BTreeMap::new();
        let mut main = None;
        self.skip_separators();
        while !self.at(&TokenKind::Eof) {
            if self.at_identifier("def") {
                self.advance();
                let (name, span) = self.identifier()?;
                self.expect(TokenKind::Equal, "expected `=` after definition name")?;
                let pipeline = self.pipeline()?;
                if definitions.insert(name.clone(), pipeline).is_some() {
                    return Err(PulseScriptError::at(
                        span,
                        format!("definition `{name}` is duplicated"),
                    ));
                }
                if definitions.len() > MAX_DEFINITIONS {
                    return Err(PulseScriptError::at(
                        span,
                        format!("definition count exceeds {MAX_DEFINITIONS}"),
                    ));
                }
            } else if main.is_some() {
                return Err(PulseScriptError::at(
                    self.current().span,
                    "only one main pipeline is allowed",
                ));
            } else {
                main = Some(self.pipeline()?);
            }
            self.consume_terminator()?;
            self.skip_separators();
        }
        let main = main.ok_or_else(|| {
            PulseScriptError::at(self.current().span, "script requires a main pipeline")
        })?;
        Ok(Program { definitions, main })
    }

    fn pipeline(&mut self) -> Result<Pipeline, PulseScriptError> {
        let mut pipeline = Vec::new();
        if self.at_identifier("seed") {
            self.advance();
            self.expect(TokenKind::Pipe, "expected `|>` after `seed`")?;
        }
        loop {
            pipeline.push(self.invocation()?);
            if self.consume(&TokenKind::Pipe) {
                self.skip_newlines();
                continue;
            }
            if self.at(&TokenKind::Newline) {
                let saved = self.cursor;
                self.skip_newlines();
                if self.consume(&TokenKind::Pipe) {
                    self.skip_newlines();
                    continue;
                }
                self.cursor = saved;
            }
            break;
        }
        Ok(pipeline)
    }

    fn invocation(&mut self) -> Result<Invocation, PulseScriptError> {
        let (name, span) = self.identifier()?;
        self.expect(TokenKind::LeftParen, "expected `(` after transform name")?;
        let mut arguments = BTreeMap::new();
        if !self.at(&TokenKind::RightParen) {
            loop {
                let (argument_name, argument_span) = self.identifier()?;
                self.expect(TokenKind::Equal, "expected `=` after argument name")?;
                let value = self.value()?;
                if arguments.insert(argument_name.clone(), value).is_some() {
                    return Err(PulseScriptError::at(
                        argument_span,
                        format!("argument `{argument_name}` is duplicated"),
                    ));
                }
                if arguments.len() > MAX_ARGUMENTS {
                    return Err(PulseScriptError::at(
                        argument_span,
                        format!("argument count exceeds {MAX_ARGUMENTS}"),
                    ));
                }
                if !self.consume(&TokenKind::Comma) {
                    break;
                }
            }
        }
        self.expect(TokenKind::RightParen, "expected `)` after arguments")?;
        let saved = self.cursor;
        self.skip_newlines();
        let condition = if self.at_identifier("when") {
            self.advance();
            self.condition()?
        } else {
            self.cursor = saved;
            Condition::Always
        };
        Ok(Invocation {
            name,
            arguments,
            condition,
            span,
        })
    }

    fn value(&mut self) -> Result<Value, PulseScriptError> {
        match self.current().kind.clone() {
            TokenKind::Integer(value) => {
                self.advance();
                Ok(Value::Integer(value))
            }
            TokenKind::LeftBracket => Ok(Value::List(self.integer_list()?)),
            TokenKind::Identifier(name) if name == "choose" => self.choice(),
            TokenKind::Identifier(name) => {
                self.advance();
                Ok(Value::Identifier(name))
            }
            _ => Err(PulseScriptError::at(
                self.current().span,
                "expected an integer, identifier, list, or choose(...) expression",
            )),
        }
    }

    fn choice(&mut self) -> Result<Value, PulseScriptError> {
        let span = self.current().span;
        self.advance();
        self.expect(TokenKind::LeftParen, "expected `(` after `choose`")?;
        let mut values = None;
        let mut weights = None;
        let mut seed_offset = 0;
        if self.at(&TokenKind::LeftBracket) {
            values = Some(self.integer_list()?);
            self.expect(TokenKind::Comma, "expected weighted choice arguments")?;
        }
        while !self.at(&TokenKind::RightParen) {
            let (name, argument_span) = self.identifier()?;
            self.expect(TokenKind::Equal, "expected `=` in weighted choice")?;
            match name.as_str() {
                "values" => values = Some(self.integer_list()?),
                "weights" => {
                    let raw = self.integer_list()?;
                    weights = Some(
                        raw.into_iter()
                            .map(|weight| {
                                u16::try_from(weight).map_err(|_| {
                                    PulseScriptError::at(
                                        argument_span,
                                        "choice weights must be integers from 1 to 65535",
                                    )
                                })
                            })
                            .collect::<Result<Vec<_>, _>>()?,
                    );
                }
                "seed" => {
                    seed_offset = u64::try_from(self.integer()?).map_err(|_| {
                        PulseScriptError::at(argument_span, "choice seed must be non-negative")
                    })?;
                }
                _ => {
                    return Err(PulseScriptError::at(
                        argument_span,
                        format!("unknown choose argument `{name}`"),
                    ));
                }
            }
            if !self.consume(&TokenKind::Comma) {
                break;
            }
        }
        self.expect(TokenKind::RightParen, "expected `)` after weighted choice")?;
        let values = values.ok_or_else(|| PulseScriptError::at(span, "choose requires values"))?;
        let weights =
            weights.ok_or_else(|| PulseScriptError::at(span, "choose requires weights"))?;
        if values.len() < 2 || values.len() != weights.len() || weights.contains(&0) {
            return Err(PulseScriptError::at(
                span,
                "choose requires 2-256 values and the same number of positive weights",
            ));
        }
        Ok(Value::Choice {
            values,
            weights,
            seed_offset,
        })
    }

    fn condition(&mut self) -> Result<Condition, PulseScriptError> {
        if self.at_identifier("cycle") {
            let span = self.current().span;
            self.advance();
            self.expect(TokenKind::Percent, "expected `%` after `cycle`")?;
            let period = u16::try_from(self.integer()?)
                .map_err(|_| PulseScriptError::at(span, "cycle period must be from 1 to 65535"))?;
            self.expect(TokenKind::EqualEqual, "expected `==` in cycle condition")?;
            let offset = u16::try_from(self.integer()?)
                .map_err(|_| PulseScriptError::at(span, "cycle offset must be from 0 to 65535"))?;
            if period == 0 || offset >= period {
                return Err(PulseScriptError::at(
                    span,
                    "cycle condition requires 0 <= offset < period",
                ));
            }
            return Ok(Condition::Every { period, offset });
        }
        if self.at_identifier("chance") {
            let span = self.current().span;
            self.advance();
            self.expect(TokenKind::LeftParen, "expected `(` after chance")?;
            let mut probability_milli = None;
            let mut seed_offset = 0;
            while !self.at(&TokenKind::RightParen) {
                let (name, argument_span) = self.identifier()?;
                self.expect(TokenKind::Equal, "expected `=` in chance condition")?;
                match name.as_str() {
                    "probability" => {
                        probability_milli = Some(u16::try_from(self.integer()?).map_err(|_| {
                            PulseScriptError::at(
                                argument_span,
                                "chance probability must be from 0 to 1000",
                            )
                        })?);
                    }
                    "seed" => {
                        seed_offset = u64::try_from(self.integer()?).map_err(|_| {
                            PulseScriptError::at(argument_span, "chance seed must be non-negative")
                        })?;
                    }
                    _ => {
                        return Err(PulseScriptError::at(
                            argument_span,
                            format!("unknown chance argument `{name}`"),
                        ));
                    }
                }
                if !self.consume(&TokenKind::Comma) {
                    break;
                }
            }
            self.expect(TokenKind::RightParen, "expected `)` after chance")?;
            let probability_milli = probability_milli
                .ok_or_else(|| PulseScriptError::at(span, "chance requires probability"))?;
            if probability_milli > 1_000 {
                return Err(PulseScriptError::at(
                    span,
                    "chance probability must be from 0 to 1000",
                ));
            }
            return Ok(Condition::Probability {
                probability_milli,
                seed_offset,
            });
        }
        Err(PulseScriptError::at(
            self.current().span,
            "expected `cycle % period == offset` or `chance(probability=..., seed=...)`",
        ))
    }

    fn integer_list(&mut self) -> Result<Vec<i64>, PulseScriptError> {
        let span = self.current().span;
        self.expect(TokenKind::LeftBracket, "expected `[`")?;
        let mut values = Vec::new();
        if !self.at(&TokenKind::RightBracket) {
            loop {
                values.push(self.integer()?);
                if values.len() > MAX_LIST_ITEMS {
                    return Err(PulseScriptError::at(
                        span,
                        format!("list length exceeds {MAX_LIST_ITEMS}"),
                    ));
                }
                if !self.consume(&TokenKind::Comma) {
                    break;
                }
            }
        }
        self.expect(TokenKind::RightBracket, "expected `]`")?;
        if values.is_empty() {
            return Err(PulseScriptError::at(span, "lists cannot be empty"));
        }
        Ok(values)
    }

    fn integer(&mut self) -> Result<i64, PulseScriptError> {
        let TokenKind::Integer(value) = &self.current().kind else {
            return Err(PulseScriptError::at(
                self.current().span,
                "expected an integer",
            ));
        };
        let value = *value;
        self.advance();
        Ok(value)
    }

    fn identifier(&mut self) -> Result<(String, Span), PulseScriptError> {
        let token = self.current().clone();
        let TokenKind::Identifier(name) = token.kind else {
            return Err(PulseScriptError::at(token.span, "expected an identifier"));
        };
        self.advance();
        Ok((name, token.span))
    }

    fn consume_terminator(&mut self) -> Result<(), PulseScriptError> {
        if self.consume(&TokenKind::Semicolon) || self.consume(&TokenKind::Newline) {
            return Ok(());
        }
        if self.at(&TokenKind::Eof) {
            return Ok(());
        }
        Err(PulseScriptError::at(
            self.current().span,
            "expected a newline or `;` after pipeline",
        ))
    }

    fn skip_separators(&mut self) {
        while self.consume(&TokenKind::Newline) || self.consume(&TokenKind::Semicolon) {}
    }

    fn skip_newlines(&mut self) {
        while self.consume(&TokenKind::Newline) {}
    }

    fn expect(&mut self, kind: TokenKind, message: &'static str) -> Result<(), PulseScriptError> {
        if self.consume(&kind) {
            Ok(())
        } else {
            Err(PulseScriptError::at(self.current().span, message))
        }
    }

    fn consume(&mut self, kind: &TokenKind) -> bool {
        if self.at(kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn at(&self, kind: &TokenKind) -> bool {
        std::mem::discriminant(&self.current().kind) == std::mem::discriminant(kind)
    }

    fn at_identifier(&self, expected: &str) -> bool {
        matches!(&self.current().kind, TokenKind::Identifier(name) if name == expected)
    }

    fn current(&self) -> &Token {
        &self.tokens[self.cursor]
    }

    fn advance(&mut self) {
        if !self.at(&TokenKind::Eof) {
            self.cursor += 1;
        }
    }
}
