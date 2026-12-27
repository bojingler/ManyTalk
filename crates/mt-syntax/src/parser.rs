//! Recursive-descent parser for methods and doits; see the crate docs for the grammar.
//!
//! The parser streams tokens from [`Lexer`] with one token of lookahead (needed for
//! `identifier :=` and for fusing `-` with an adjacent number). It never panics: every
//! unexpected token or lexical error becomes a [`ParseError`] carrying a span and a message
//! that names what was expected and what was found.

use crate::ast::{
    BlockNode, DoItNode, Expression, Literal, Message, MessageKind, MethodNode, Pragma, Statement,
    Temporary, TemporaryForm, Variable,
};
use crate::lexer::{Lexer, NumberKind, NumberParts, Token, TokenKind, is_reserved_word};
use crate::nesting::{self, MOST_BLOCKS, MOST_LEVELS};
use crate::{ParseError, Span};

/// Parses a method definition: pattern, pragmas, temporaries and statements.
pub fn parse_method(source: &str) -> Result<MethodNode, ParseError> {
    parse(source, Parser::method)
}

/// Parses a doit: optional temporaries followed by statements (including `^` returns).
pub fn parse_doit(source: &str) -> Result<DoItNode, ParseError> {
    parse(source, Parser::doit)
}

/// Parses a doit and returns only its statements; use [`parse_doit`] to keep the
/// temporaries declaration. Bare statements know no height and are walked and dropped where the
/// caller is, so they nest no deeper than that stack is for ([`nesting::levels_here`]).
pub fn parse_expressions(source: &str) -> Result<Vec<Statement>, ParseError> {
    let mut doit = Parser::new(source)?.doit()?;
    Ok(std::mem::take(&mut doit.statements))
}

/// Parses `source` here, and on a stack of its own if it nests too deep for this one.
fn parse<'s, T: Send>(
    source: &'s str,
    unit: fn(&mut Parser<'s>) -> Result<T, ParseError>,
) -> Result<T, ParseError> {
    let parse = || Parser::new(source).and_then(|mut parser| unit(&mut parser));
    match parse() {
        Err(error) if error.too_deep && nesting::levels_here() < MOST_LEVELS => {
            nesting::on_own_stack(parse)
                .unwrap_or_else(|no_stack| Err(ParseError::new(no_stack.to_string(), error.span)))
        }
        parsed => parsed,
    }
}

fn is_literal_word(name: &str) -> bool {
    matches!(name, "nil" | "true" | "false")
}

/// Removes the surrounding quotes of a string or quoted-symbol token and resolves `''`.
fn unquote(text: &str) -> String {
    let inner = text.get(1..text.len().saturating_sub(1)).unwrap_or("");
    inner.replace("''", "'")
}

struct Parser<'a> {
    src: &'a str,
    lexer: Lexer<'a>,
    /// The current token.
    tok: Token,
    /// The token after the current one, or the lexical error that prevented producing it.
    peek: Result<Token, ParseError>,
    /// End offset of the most recently consumed token.
    last_end: usize,
    /// Start offset of the selector of the most recently built message send.
    selector_start: usize,
    /// The most levels the thread's stack is for ([`nesting`]).
    most_levels: u32,
    /// The expressions, initialisers and literal arrays around the current token that are not
    /// complete yet.
    open: u32,
    /// The blocks among them.
    open_blocks: u32,
    /// The height of what was parsed last: an expression, a literal, or the greatest of several
    /// statements, arguments, declarations or pragmas.
    levels: u32,
}

impl<'a> Parser<'a> {
    fn new(src: &'a str) -> Result<Self, ParseError> {
        let mut lexer = Lexer::new(src);
        let tok = lexer.next_token()?;
        let peek = lexer.next_token();
        Ok(Self {
            src,
            lexer,
            tok,
            peek,
            last_end: 0,
            selector_start: 0,
            most_levels: nesting::levels_here(),
            open: 0,
            open_blocks: 0,
            levels: 0,
        })
    }

    // ----- nesting --------------------------------------------------------------------

    fn too_deep<T>(&self) -> Result<T, ParseError> {
        Err(ParseError::too_deep(
            self.most_levels,
            "levels",
            self.tok.span,
        ))
    }

    /// Notes that an expression, an initialiser or a literal array begins. The parser descends
    /// through one of the three for every level; `self.open` counts back when it is complete.
    fn descend(&mut self) -> Result<(), ParseError> {
        self.open += 1;
        if self.open > self.most_levels {
            return self.too_deep();
        }
        Ok(())
    }

    /// Notes a node over parts whose greatest height is `parts`.
    fn node_over(&mut self, parts: u32) -> Result<(), ParseError> {
        self.levels = parts + 1;
        if self.levels > self.most_levels {
            return self.too_deep();
        }
        Ok(())
    }

    // ----- token access ---------------------------------------------------------------

    /// Consumes and returns the current token.
    fn advance(&mut self) -> Result<Token, ParseError> {
        let next = std::mem::replace(&mut self.peek, self.lexer.next_token())?;
        let consumed = std::mem::replace(&mut self.tok, next);
        self.last_end = consumed.span.end;
        Ok(consumed)
    }

    fn text(&self, token: Token) -> &'a str {
        token.text(self.src)
    }

    fn at(&self, kind: TokenKind) -> bool {
        self.tok.kind == kind
    }

    fn at_binary(&self, selector: &str) -> bool {
        self.at(TokenKind::Binary) && self.text(self.tok) == selector
    }

    /// Whether the current token is an identifier usable as a cascade message selector
    /// (any identifier but the literal words; after a primary, `x true` *is* a unary send).
    fn at_cascade_selector(&self) -> bool {
        self.at(TokenKind::Identifier) && !is_literal_word(self.text(self.tok))
    }

    /// Whether the current token is a lone `-` immediately followed by a number.
    fn at_negative_number(&self) -> bool {
        self.at_binary("-")
            && matches!(
                self.peek,
                Ok(Token { kind: TokenKind::Integer | TokenKind::Float | TokenKind::ScaledDecimal, span })
                    if span.start == self.tok.span.end
            )
    }

    fn peek_kind(&self) -> Option<TokenKind> {
        self.peek.as_ref().ok().map(|t| t.kind)
    }

    fn err<T>(&self, message: impl Into<String>, span: Span) -> Result<T, ParseError> {
        Err(ParseError::new(message, span))
    }

    fn describe(&self) -> String {
        let text = self.text(self.tok);
        match self.tok.kind {
            TokenKind::Identifier => format!("identifier '{text}'"),
            TokenKind::Keyword => format!("keyword '{text}'"),
            TokenKind::Binary => format!("binary selector '{text}'"),
            TokenKind::Integer | TokenKind::Float | TokenKind::ScaledDecimal => {
                format!("number '{text}'")
            }
            TokenKind::String => "string literal".to_string(),
            TokenKind::Symbol => format!("symbol '{text}'"),
            TokenKind::Character => format!("character literal '{text}'"),
            TokenKind::Eof => "end of input".to_string(),
            _ => format!("'{text}'"),
        }
    }

    fn position(&self, span: Span) -> String {
        let (line, column) = span.line_column(self.src);
        format!("line {line}, column {column}")
    }

    // ----- top level ------------------------------------------------------------------

    fn method(&mut self) -> Result<MethodNode, ParseError> {
        let start = self.tok.span.start;
        let (selector, arguments) = self.pattern()?;
        let mut pragmas = self.pragmas()?;
        let mut levels = self.levels;
        let temporaries = self.temporaries()?;
        levels = levels.max(self.levels);
        pragmas.extend(self.pragmas()?);
        levels = levels.max(self.levels);
        let statements = self.statements(TokenKind::Eof)?;
        levels = levels.max(self.levels);
        Ok(MethodNode {
            selector,
            arguments,
            temporaries,
            pragmas,
            statements,
            comments: self.lexer.take_comments(),
            span: Span::new(start, self.last_end),
            levels,
        })
    }

    fn doit(&mut self) -> Result<DoItNode, ParseError> {
        let start = self.tok.span.start;
        let temporaries = self.temporaries()?;
        let mut levels = self.levels;
        let statements = self.statements(TokenKind::Eof)?;
        levels = levels.max(self.levels);
        Ok(DoItNode {
            temporaries,
            statements,
            comments: self.lexer.take_comments(),
            span: Span::new(start, self.last_end),
            levels,
        })
    }

    fn pattern(&mut self) -> Result<(String, Vec<Variable>), ParseError> {
        match self.tok.kind {
            TokenKind::Identifier => {
                let token = self.advance()?;
                Ok((self.text(token).to_string(), Vec::new()))
            }
            TokenKind::Binary => {
                let token = self.advance()?;
                let argument = self.variable_name("argument name")?;
                Ok((self.text(token).to_string(), vec![argument]))
            }
            TokenKind::Keyword => {
                let mut selector = String::new();
                let mut arguments = Vec::new();
                while self.at(TokenKind::Keyword) {
                    let token = self.advance()?;
                    selector.push_str(self.text(token));
                    arguments.push(self.variable_name("argument name")?);
                }
                Ok((selector, arguments))
            }
            _ => self.err(
                format!("method pattern expected, found {}", self.describe()),
                self.tok.span,
            ),
        }
    }

    /// Parses an identifier that declares a variable; reserved words are rejected.
    fn variable_name(&mut self, what: &str) -> Result<Variable, ParseError> {
        if !self.at(TokenKind::Identifier) {
            return self.err(
                format!("{what} expected, found {}", self.describe()),
                self.tok.span,
            );
        }
        let name = self.text(self.tok);
        if is_reserved_word(name) {
            return self.err(
                format!("reserved word '{name}' cannot be used as {what}"),
                self.tok.span,
            );
        }
        let token = self.advance()?;
        Ok(Variable {
            name: name.to_string(),
            span: token.span,
        })
    }

    // ----- declarations ---------------------------------------------------------------

    fn pragmas(&mut self) -> Result<Vec<Pragma>, ParseError> {
        let mut pragmas = Vec::new();
        let mut levels = 0;
        while self.at_binary("<") {
            pragmas.push(self.pragma(&mut levels)?);
        }
        self.levels = levels;
        Ok(pragmas)
    }

    /// Parses one pragma; `levels` grows to the height of its arguments.
    fn pragma(&mut self, levels: &mut u32) -> Result<Pragma, ParseError> {
        let open = self.advance()?;
        let mut arguments = Vec::new();
        let selector = match self.tok.kind {
            TokenKind::Identifier => {
                let token = self.advance()?;
                self.text(token).to_string()
            }
            TokenKind::Keyword => {
                let primitive = self.text(self.tok) == "primitive:";
                let mut selector = String::new();
                while self.at(TokenKind::Keyword) {
                    let token = self.advance()?;
                    selector.push_str(self.text(token));
                    arguments.push(self.pragma_argument(primitive)?);
                    *levels = self.levels.max(*levels);
                }
                selector
            }
            TokenKind::Binary if !self.at_binary(">") => {
                let token = self.advance()?;
                arguments.push(self.pragma_argument(false)?);
                *levels = self.levels.max(*levels);
                self.text(token).to_string()
            }
            _ => {
                return self.err(
                    format!(
                        "pragma selector expected after '<', found {}",
                        self.describe()
                    ),
                    self.tok.span,
                );
            }
        };
        if !self.at_binary(">") {
            return self.err(
                format!("'>' expected to close pragma, found {}", self.describe()),
                self.tok.span,
            );
        }
        let close = self.advance()?;
        Ok(Pragma {
            selector,
            arguments,
            span: open.span.to(close.span),
        })
    }

    /// A pragma argument is a literal; a `primitive:` pragma also takes bare identifiers
    /// (`<primitive: 72 error: ec>`), recorded as symbols.
    fn pragma_argument(&mut self, allow_identifier: bool) -> Result<Literal, ParseError> {
        if allow_identifier
            && self.at(TokenKind::Identifier)
            && !is_literal_word(self.text(self.tok))
        {
            let token = self.advance()?;
            self.levels = 1;
            return Ok(Literal::Symbol(self.text(token).to_string()));
        }
        match self.literal() {
            Ok((literal, _)) => Ok(literal),
            Err(error) if error.too_deep => Err(error),
            Err(_) => self.err(
                format!(
                    "literal expected as pragma argument, found {}",
                    self.describe()
                ),
                self.tok.span,
            ),
        }
    }

    /// Parses `| a b |` (or `||`) if present.
    fn temporaries(&mut self) -> Result<Vec<Temporary>, ParseError> {
        self.levels = 0;
        if self.at_binary("||") {
            self.advance()?;
            return Ok(Vec::new());
        }
        if !self.at_binary("|") {
            return Ok(Vec::new());
        }
        self.advance()?;
        self.temporaries_after_bar()
    }

    /// Parses the declarations and closing bar of a temporaries list whose opening bar is
    /// consumed (ADR-012 §1): `x`, `var x` (`var` is a marker only when an identifier follows
    /// it, so `| var |` still declares a temporary named `var`) and `x := primary`.
    fn temporaries_after_bar(&mut self) -> Result<Vec<Temporary>, ParseError> {
        let mut temporaries = Vec::new();
        let mut levels = 0;
        while self.at(TokenKind::Identifier) {
            let declaration = self.temporary()?;
            let initialised = matches!(declaration.form, TemporaryForm::Initialised { .. });
            if initialised {
                levels = self.levels.max(levels);
            }
            temporaries.push(declaration);
            if initialised && !self.at(TokenKind::Identifier) && !self.at_binary("|") {
                return self.err(
                    format!(
                        "'|' or a declaration expected after the initialiser, found {}: an initialiser is a literal, a variable, a block or a parenthesised expression (write `| x := (a foo: b) |`)",
                        self.describe()
                    ),
                    self.tok.span,
                );
            }
        }
        if !self.at_binary("|") {
            return self.err(
                format!(
                    "'|' expected to close temporaries, found {}",
                    self.describe()
                ),
                self.tok.span,
            );
        }
        self.advance()?;
        self.levels = levels;
        Ok(temporaries)
    }

    /// Parses one declaration of a temporaries list; the current token is an identifier.
    fn temporary(&mut self) -> Result<Temporary, ParseError> {
        let start = self.tok.span;
        if self.text(self.tok) == "var" && self.peek_kind() == Some(TokenKind::Identifier) {
            let marker = self.advance()?.span;
            let variable = self.variable_name("temporary name after 'var'")?;
            if self.at(TokenKind::Assign) {
                return self.err(
                    format!(
                        "a 'var' cell takes no initialiser: declare `| var {} |` and assign it in a statement",
                        variable.name
                    ),
                    self.tok.span,
                );
            }
            let span = marker.to(variable.span);
            return Ok(Temporary {
                variable,
                form: TemporaryForm::Var { marker },
                span,
            });
        }
        let variable = self.variable_name("temporary name")?;
        if !self.at(TokenKind::Assign) {
            return Ok(Temporary::plain(variable));
        }
        self.advance()?;
        self.descend()?;
        let initialiser = self.primary()?;
        self.open -= 1;
        let span = start.to(initialiser.span());
        Ok(Temporary {
            variable,
            form: TemporaryForm::Initialised { initialiser },
            span,
        })
    }

    // ----- statements -----------------------------------------------------------------

    /// Parses statements up to `closer` (which is not consumed) or end of input.
    fn statements(&mut self, closer: TokenKind) -> Result<Vec<Statement>, ParseError> {
        let mut statements = Vec::new();
        let mut levels = 0;
        self.skip_periods()?;
        while !self.at(closer) && !self.at(TokenKind::Eof) {
            let statement = self.statement()?;
            levels = self.levels.max(levels);
            let span = statement.span();
            statements.push(statement);
            if self.at(TokenKind::Period) {
                self.skip_periods()?;
            } else if !self.at(closer) && !self.at(TokenKind::Eof) {
                return self.unexpected_after_statement(closer, span);
            }
        }
        self.levels = levels;
        Ok(statements)
    }

    fn skip_periods(&mut self) -> Result<(), ParseError> {
        while self.at(TokenKind::Period) {
            self.advance()?;
        }
        Ok(())
    }

    fn unexpected_after_statement<T>(
        &self,
        closer: TokenKind,
        statement: Span,
    ) -> Result<T, ParseError> {
        let expected = match closer {
            TokenKind::RBracket => "'.' or ']'",
            TokenKind::RBrace => "'.' or '}'",
            _ => "'.' or end of input",
        };
        match self.tok.kind {
            TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace => {
                self.err(format!("unmatched {}", self.describe()), self.tok.span)
            }
            TokenKind::Assign => self.err(
                "invalid assignment target: only a variable can be assigned to",
                statement,
            ),
            _ => self.err(
                format!(
                    "expected {expected} after statement, found {}",
                    self.describe()
                ),
                self.tok.span,
            ),
        }
    }

    fn statement(&mut self) -> Result<Statement, ParseError> {
        if self.at(TokenKind::Caret) {
            let caret = self.advance()?;
            let value = self.expression()?;
            let span = caret.span.to(value.span());
            return Ok(Statement::Return { value, span });
        }
        Ok(Statement::Expression(self.expression()?))
    }

    // ----- expressions ----------------------------------------------------------------

    /// Assignment level: `identifier := expression` or a cascade.
    fn expression(&mut self) -> Result<Expression, ParseError> {
        self.descend()?;
        let expression = self.assignment()?;
        self.open -= 1;
        Ok(expression)
    }

    fn assignment(&mut self) -> Result<Expression, ParseError> {
        if self.at(TokenKind::Identifier) && self.peek_kind() == Some(TokenKind::Assign) {
            let name = self.text(self.tok);
            if is_reserved_word(name) {
                return self.err(
                    format!("cannot assign to reserved word '{name}'"),
                    self.tok.span,
                );
            }
            let target = self.advance()?;
            self.advance()?;
            let value = self.expression()?;
            self.node_over(self.levels)?;
            let target = Variable {
                name: name.to_string(),
                span: target.span,
            };
            let span = target.span.to(value.span());
            return Ok(Expression::Assignment {
                target,
                value: Box::new(value),
                span,
            });
        }
        if self.at(TokenKind::Assign) {
            return self.err("variable expected before ':='", self.tok.span);
        }
        let expression = self.cascade()?;
        if self.at(TokenKind::Assign) {
            return self.err(
                "invalid assignment target: only a variable can be assigned to",
                expression.span(),
            );
        }
        Ok(expression)
    }

    fn cascade(&mut self) -> Result<Expression, ParseError> {
        let first = self.keyword_message()?;
        if !self.at(TokenKind::Semicolon) {
            return Ok(first);
        }
        let (receiver, mut messages) = match first {
            Expression::Send {
                receiver,
                selector,
                arguments,
                kind,
                span,
            } => {
                let span = Span::new(self.selector_start, span.end);
                (
                    receiver,
                    vec![Message {
                        selector,
                        arguments,
                        kind,
                        span,
                    }],
                )
            }
            other => {
                return self.err("cascade receiver must be a message send", other.span());
            }
        };
        let mut levels = self.levels;
        while self.at(TokenKind::Semicolon) {
            self.advance()?;
            messages.push(self.cascade_message()?);
            levels = levels.max(self.levels);
        }
        self.node_over(levels)?;
        let span = messages
            .iter()
            .fold(receiver.span(), |acc, m| acc.to(m.span));
        Ok(Expression::Cascade {
            receiver,
            messages,
            span,
        })
    }

    fn cascade_message(&mut self) -> Result<Message, ParseError> {
        let start = self.tok.span.start;
        match self.tok.kind {
            TokenKind::Identifier if self.at_cascade_selector() => {
                let token = self.advance()?;
                self.levels = 0;
                Ok(Message {
                    selector: self.text(token).to_string(),
                    arguments: Vec::new(),
                    kind: MessageKind::Unary,
                    span: token.span,
                })
            }
            TokenKind::Binary => {
                let token = self.advance()?;
                let argument = self.unary_message()?;
                let span = Span::new(start, argument.span().end);
                Ok(Message {
                    selector: self.text(token).to_string(),
                    arguments: vec![argument],
                    kind: MessageKind::Binary,
                    span,
                })
            }
            TokenKind::Keyword => {
                let (selector, arguments) = self.keyword_parts()?;
                let span = Span::new(start, self.last_end);
                Ok(Message {
                    selector,
                    arguments,
                    kind: MessageKind::Keyword,
                    span,
                })
            }
            _ => self.err(
                format!(
                    "message expected after ';' in cascade, found {}",
                    self.describe()
                ),
                self.tok.span,
            ),
        }
    }

    /// Parses `kw: arg kw: arg ...` (at least one part) into a joined selector and arguments.
    fn keyword_parts(&mut self) -> Result<(String, Vec<Expression>), ParseError> {
        let mut selector = String::new();
        let mut arguments = Vec::new();
        let mut levels = 0;
        while self.at(TokenKind::Keyword) {
            let token = self.advance()?;
            selector.push_str(self.text(token));
            arguments.push(self.binary_message()?);
            levels = self.levels.max(levels);
        }
        self.levels = levels;
        Ok((selector, arguments))
    }

    fn keyword_message(&mut self) -> Result<Expression, ParseError> {
        let receiver = self.binary_message()?;
        if !self.at(TokenKind::Keyword) {
            return Ok(receiver);
        }
        let selector_start = self.tok.span.start;
        let receiver_levels = self.levels;
        let (selector, arguments) = self.keyword_parts()?;
        self.node_over(receiver_levels.max(self.levels))?;
        let span = Span::new(receiver.span().start, self.last_end);
        self.selector_start = selector_start;
        Ok(Expression::Send {
            receiver: Box::new(receiver),
            selector,
            arguments,
            kind: MessageKind::Keyword,
            span,
        })
    }

    fn binary_message(&mut self) -> Result<Expression, ParseError> {
        let mut left = self.unary_message()?;
        while self.at(TokenKind::Binary) {
            let operator = self.advance()?;
            let left_levels = self.levels;
            let right = self.unary_message()?;
            self.node_over(left_levels.max(self.levels))?;
            let span = left.span().to(right.span());
            self.selector_start = operator.span.start;
            left = Expression::Send {
                receiver: Box::new(left),
                selector: self.text(operator).to_string(),
                arguments: vec![right],
                kind: MessageKind::Binary,
                span,
            };
        }
        Ok(left)
    }

    fn unary_message(&mut self) -> Result<Expression, ParseError> {
        let mut receiver = self.primary()?;
        while self.at(TokenKind::Identifier) {
            let token = self.advance()?;
            self.node_over(self.levels)?;
            let span = receiver.span().to(token.span);
            self.selector_start = token.span.start;
            receiver = Expression::Send {
                receiver: Box::new(receiver),
                selector: self.text(token).to_string(),
                arguments: Vec::new(),
                kind: MessageKind::Unary,
                span,
            };
        }
        Ok(receiver)
    }

    fn primary(&mut self) -> Result<Expression, ParseError> {
        match self.tok.kind {
            TokenKind::Identifier if !is_literal_word(self.text(self.tok)) => {
                let token = self.advance()?;
                self.levels = 1;
                Ok(Expression::Variable(Variable {
                    name: self.text(token).to_string(),
                    span: token.span,
                }))
            }
            TokenKind::Identifier
            | TokenKind::Integer
            | TokenKind::Float
            | TokenKind::ScaledDecimal
            | TokenKind::String
            | TokenKind::Symbol
            | TokenKind::Character
            | TokenKind::LiteralArrayOpen
            | TokenKind::ByteArrayOpen => {
                let (value, span) = self.literal()?;
                Ok(Expression::Literal { value, span })
            }
            TokenKind::Binary if self.at_negative_number() => {
                let (value, span) = self.literal()?;
                Ok(Expression::Literal { value, span })
            }
            TokenKind::LParen => {
                let open = self.advance()?;
                let mut inner = self.expression()?;
                if !self.at(TokenKind::RParen) {
                    return self.err(
                        format!(
                            "')' expected to close parenthesis opened at {}, found {}",
                            self.position(open.span),
                            self.describe()
                        ),
                        self.tok.span,
                    );
                }
                let close = self.advance()?;
                set_span(&mut inner, open.span.to(close.span));
                Ok(inner)
            }
            TokenKind::LBracket => Ok(Expression::Block(self.block()?)),
            TokenKind::LBrace => self.brace_array(),
            TokenKind::Colon => self.err(
                "unexpected ':' — block parameters are only allowed at the start of a block",
                self.tok.span,
            ),
            TokenKind::Caret => self.err(
                "unexpected '^' — a return must start a statement",
                self.tok.span,
            ),
            _ => self.err(
                format!("expression expected, found {}", self.describe()),
                self.tok.span,
            ),
        }
    }

    fn block(&mut self) -> Result<BlockNode, ParseError> {
        let open = self.advance()?;
        self.open_blocks += 1;
        if self.open_blocks > MOST_BLOCKS {
            return Err(ParseError::too_deep(MOST_BLOCKS, "blocks", open.span));
        }
        self.levels = 0;
        let mut arguments = Vec::new();
        while self.at(TokenKind::Colon) {
            self.advance()?;
            arguments.push(self.variable_name("block parameter name")?);
        }
        let temporaries = if arguments.is_empty() {
            self.temporaries()?
        } else if self.at_binary("|") {
            self.advance()?;
            self.temporaries()?
        } else if self.at_binary("||") {
            self.advance()?;
            self.temporaries_after_bar()?
        } else if self.at(TokenKind::RBracket) {
            Vec::new()
        } else {
            return self.err(
                format!(
                    "'|' expected after block parameters, found {}",
                    self.describe()
                ),
                self.tok.span,
            );
        };
        let declared = self.levels;
        let statements = self.statements(TokenKind::RBracket)?;
        self.node_over(declared.max(self.levels))?;
        self.open_blocks -= 1;
        if !self.at(TokenKind::RBracket) {
            return self.err(
                format!(
                    "']' expected to close block opened at {}, found {}",
                    self.position(open.span),
                    self.describe()
                ),
                self.tok.span,
            );
        }
        let close = self.advance()?;
        Ok(BlockNode {
            arguments,
            temporaries,
            statements,
            span: open.span.to(close.span),
        })
    }

    fn brace_array(&mut self) -> Result<Expression, ParseError> {
        let open = self.advance()?;
        let statements = self.statements(TokenKind::RBrace)?;
        self.node_over(self.levels)?;
        if !self.at(TokenKind::RBrace) {
            return self.err(
                format!(
                    "'}}' expected to close brace array opened at {}, found {}",
                    self.position(open.span),
                    self.describe()
                ),
                self.tok.span,
            );
        }
        let close = self.advance()?;
        Ok(Expression::BraceArray {
            elements: statements,
            span: open.span.to(close.span),
        })
    }

    // ----- literals -------------------------------------------------------------------

    /// Parses one literal (a literal token, a negative number, or a literal array).
    fn literal(&mut self) -> Result<(Literal, Span), ParseError> {
        self.levels = 1;
        match self.tok.kind {
            TokenKind::Integer | TokenKind::Float | TokenKind::ScaledDecimal => {
                let token = self.advance()?;
                Ok((self.number(token.span)?, token.span))
            }
            TokenKind::Binary if self.at_negative_number() => {
                let minus = self.advance()?;
                let number = self.advance()?;
                let span = minus.span.to(number.span);
                Ok((self.number(span)?, span))
            }
            TokenKind::String => {
                let token = self.advance()?;
                Ok((Literal::String(unquote(self.text(token))), token.span))
            }
            TokenKind::Symbol => {
                let token = self.advance()?;
                let body = self.text(token).trim_start_matches('#');
                let name = if body.starts_with('\'') {
                    unquote(body)
                } else {
                    body.to_string()
                };
                Ok((Literal::Symbol(name), token.span))
            }
            TokenKind::Character => {
                let token = self.advance()?;
                let c = self.text(token).chars().nth(1).unwrap_or('\0');
                Ok((Literal::Character(c), token.span))
            }
            TokenKind::LiteralArrayOpen => self.literal_array(),
            TokenKind::ByteArrayOpen => self.byte_array(),
            TokenKind::Identifier if is_literal_word(self.text(self.tok)) => {
                let token = self.advance()?;
                let value = match self.text(token) {
                    "nil" => Literal::Nil,
                    "true" => Literal::True,
                    _ => Literal::False,
                };
                Ok((value, token.span))
            }
            _ => self.err(
                format!("literal expected, found {}", self.describe()),
                self.tok.span,
            ),
        }
    }

    fn number(&self, span: Span) -> Result<Literal, ParseError> {
        let text = span.slice(self.src);
        let parts = NumberParts::parse(text)
            .ok_or_else(|| ParseError::new(format!("invalid number '{text}'"), span))?;
        Ok(match parts.kind() {
            NumberKind::Integer => Literal::Integer {
                text: text.to_string(),
                value: parts.integer_value(),
            },
            NumberKind::Float => Literal::Float {
                text: text.to_string(),
                value: parts.float_value(),
            },
            NumberKind::ScaledDecimal => Literal::ScaledDecimal {
                text: text.to_string(),
                scale: parts.scale.unwrap_or(0),
            },
        })
    }

    /// Parses `#( ... )` or a nested `( ... )`; the opening token is current.
    fn literal_array(&mut self) -> Result<(Literal, Span), ParseError> {
        let open = self.advance()?;
        self.descend()?;
        let mut elements = Vec::new();
        let mut levels = 0;
        loop {
            match self.tok.kind {
                TokenKind::RParen => {
                    let close = self.advance()?;
                    self.node_over(levels)?;
                    self.open -= 1;
                    return Ok((Literal::Array(elements), open.span.to(close.span)));
                }
                TokenKind::Eof => {
                    return self.err(
                        format!(
                            "')' expected to close literal array opened at {}",
                            self.position(open.span)
                        ),
                        self.tok.span,
                    );
                }
                TokenKind::LParen => {
                    elements.push(self.literal_array()?.0);
                    levels = self.levels.max(levels);
                }
                TokenKind::Identifier if !is_literal_word(self.text(self.tok)) => {
                    let token = self.advance()?;
                    elements.push(Literal::Symbol(self.text(token).to_string()));
                }
                TokenKind::Keyword => {
                    // `#(at:put: a:b)` — adjacent keyword parts (and a trailing identifier)
                    // form one symbol, as in Pharo.
                    let token = self.advance()?;
                    let mut name = self.text(token).to_string();
                    let mut end = token.span.end;
                    while matches!(self.tok.kind, TokenKind::Keyword | TokenKind::Identifier)
                        && self.tok.span.start == end
                    {
                        let part = self.advance()?;
                        name.push_str(self.text(part));
                        end = part.span.end;
                        if part.kind == TokenKind::Identifier {
                            break;
                        }
                    }
                    elements.push(Literal::Symbol(name));
                }
                TokenKind::Binary if !self.at_negative_number() => {
                    let token = self.advance()?;
                    elements.push(Literal::Symbol(self.text(token).to_string()));
                }
                // Pharo tolerance: punctuation inside a literal array becomes a symbol
                // (its FFI structure descriptors are written `#( double x; double y; )`).
                TokenKind::Period
                | TokenKind::Semicolon
                | TokenKind::Caret
                | TokenKind::Colon
                | TokenKind::Assign
                | TokenKind::LBracket
                | TokenKind::RBracket
                | TokenKind::LBrace
                | TokenKind::RBrace => {
                    let token = self.advance()?;
                    elements.push(Literal::Symbol(self.text(token).to_string()));
                }
                _ => {
                    elements.push(self.literal()?.0);
                    levels = self.levels.max(levels);
                }
            }
        }
    }

    /// Parses `#[ ... ]`; the opening token is current.
    fn byte_array(&mut self) -> Result<(Literal, Span), ParseError> {
        let open = self.advance()?;
        let mut bytes = Vec::new();
        loop {
            match self.tok.kind {
                TokenKind::RBracket => {
                    let close = self.advance()?;
                    return Ok((Literal::ByteArray(bytes), open.span.to(close.span)));
                }
                TokenKind::Integer => {
                    let token = self.advance()?;
                    let value = NumberParts::parse(self.text(token))
                        .and_then(|parts| parts.integer_value())
                        .and_then(|value| u8::try_from(value).ok());
                    match value {
                        Some(byte) => bytes.push(byte),
                        None => {
                            return self.err(
                                format!(
                                    "byte array elements must be integers between 0 and 255, found '{}'",
                                    self.text(token)
                                ),
                                token.span,
                            );
                        }
                    }
                }
                TokenKind::Eof => {
                    return self.err(
                        format!(
                            "']' expected to close byte array opened at {}",
                            self.position(open.span)
                        ),
                        self.tok.span,
                    );
                }
                _ => {
                    return self.err(
                        format!(
                            "byte array elements must be integers between 0 and 255, found {}",
                            self.describe()
                        ),
                        self.tok.span,
                    );
                }
            }
        }
    }
}

/// Overwrites the span of an expression (used to include surrounding parentheses).
fn set_span(expression: &mut Expression, new_span: Span) {
    match expression {
        Expression::Literal { span, .. }
        | Expression::Assignment { span, .. }
        | Expression::Send { span, .. }
        | Expression::Cascade { span, .. }
        | Expression::BraceArray { span, .. } => *span = new_span,
        Expression::Variable(v) => v.span = new_span,
        Expression::Block(b) => b.span = new_span,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What nests, how often it does so within 64 levels, and the column where one more is refused.
    /// The parser in the image is held to the same numbers (`DeepSourceTest >>
    /// testTheImageCountsTheLevelsAsTheRustParserDoes`).
    const WITHIN_64_LEVELS: [(&str, &str, &str, usize, usize); 14] = [
        ("(", "1", ")", 63, 65),
        ("", "1", " abs", 63, 258),
        ("", "1", " + 1", 63, 258),
        ("1 + (", "1", ")", 63, 321),
        ("1 max: (", "1", ")", 63, 513),
        ("(", "1", " max: 1)", 63, 65),
        ("(", "1", " abs; abs)", 31, 353),
        ("(1 abs; max: (", "1", "); abs)", 31, 449),
        ("a := ", "1", "", 63, 321),
        ("{ ", "1", " }", 63, 129),
        ("#(", "1", ")", 63, 129),
        ("[ ", "1", " ]", 63, 129),
        ("[ :x | ", "1", " ] value: 1", 31, 578),
        ("[ | x := ", "1", " | x ]", 63, 577),
    ];

    #[test]
    fn levels_are_counted_the_same_everywhere() {
        for (open, core, close, most, column) in WITHIN_64_LEVELS {
            let source = |times| format!("{}{core}{}", open.repeat(times), close.repeat(times));
            assert!(
                parse_expressions(&source(most)).is_ok(),
                "{open}{core}{close}"
            );
            let error = parse_expressions(&source(most + 1)).unwrap_err();
            assert_eq!(
                (error.message.as_str(), error.span.start + 1),
                ("nested too deep: more than 64 levels", column),
                "{open}{core}{close}"
            );
        }
    }

    fn method(src: &str) -> MethodNode {
        parse_method(src).unwrap_or_else(|e| panic!("{src:?}: {}", e.describe(src)))
    }

    fn method_error(src: &str) -> ParseError {
        parse_method(src).expect_err(src)
    }

    fn expression(src: &str) -> Expression {
        let statements =
            parse_expressions(src).unwrap_or_else(|e| panic!("{src:?}: {}", e.describe(src)));
        assert_eq!(statements.len(), 1, "{src:?}");
        match statements.into_iter().next() {
            Some(Statement::Expression(e)) => e,
            other => panic!("{src:?}: {other:?}"),
        }
    }

    fn expression_error(src: &str) -> ParseError {
        parse_expressions(src).expect_err(src)
    }

    fn literal(src: &str) -> Literal {
        match expression(src) {
            Expression::Literal { value, .. } => value,
            other => panic!("{src:?}: {other:?}"),
        }
    }

    fn integer(text: &str, value: i64) -> Literal {
        Literal::Integer {
            text: text.to_string(),
            value: Some(value),
        }
    }

    fn symbol(name: &str) -> Literal {
        Literal::Symbol(name.to_string())
    }

    fn variable(name: &str, start: usize) -> Expression {
        Expression::Variable(Variable {
            name: name.to_string(),
            span: Span::new(start, start + name.len()),
        })
    }

    /// Renders an expression in a compact prefix form for precedence tests.
    fn render(e: &Expression) -> String {
        match e {
            Expression::Literal { value, .. } => match value {
                Literal::Integer { text, .. }
                | Literal::Float { text, .. }
                | Literal::ScaledDecimal { text, .. } => text.clone(),
                Literal::String(s) => format!("'{s}'"),
                Literal::Symbol(s) => format!("#{s}"),
                Literal::Character(c) => format!("${c}"),
                Literal::Array(items) => format!("#({})", items.len()),
                Literal::ByteArray(bytes) => format!("#[{}]", bytes.len()),
                Literal::True => "true".into(),
                Literal::False => "false".into(),
                Literal::Nil => "nil".into(),
            },
            Expression::Variable(v) => v.name.clone(),
            Expression::Assignment { target, value, .. } => {
                format!("({} := {})", target.name, render(value))
            }
            Expression::Send {
                receiver,
                selector,
                arguments,
                ..
            } => {
                let mut out = format!("({} {selector}", render(receiver));
                for a in arguments {
                    out.push(' ');
                    out.push_str(&render(a));
                }
                out.push(')');
                out
            }
            Expression::Cascade {
                receiver, messages, ..
            } => {
                let parts: Vec<String> = messages
                    .iter()
                    .map(|m| {
                        let args: Vec<String> = m.arguments.iter().map(render).collect();
                        format!(
                            "{}{}{}",
                            m.selector,
                            if args.is_empty() { "" } else { " " },
                            args.join(" ")
                        )
                    })
                    .collect();
                format!("({}; {})", render(receiver), parts.join("; "))
            }
            Expression::Block(b) => format!(
                "[{} args, {} temps, {} stmts]",
                b.arguments.len(),
                b.temporaries.len(),
                b.statements.len()
            ),
            Expression::BraceArray { elements, .. } => format!("{{{}}}", elements.len()),
        }
    }

    #[test]
    fn method_patterns() {
        let m = method("foo ^ self");
        assert_eq!(m.selector, "foo");
        assert!(m.arguments.is_empty());
        assert_eq!(m.span, Span::new(0, 10));

        let m = method("+ aNumber ^ 1");
        assert_eq!(m.selector, "+");
        assert_eq!(m.arguments[0].name, "aNumber");
        assert_eq!(m.arguments[0].span, Span::new(2, 9));

        let m = method("| aBoolean ^ true");
        assert_eq!((m.selector.as_str(), m.arguments.len()), ("|", 1));

        let m = method("at: index put: value\r\t^ self");
        assert_eq!(m.selector, "at:put:");
        let names: Vec<_> = m.arguments.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["index", "value"]);

        assert!(method_error("").message.contains("method pattern expected"));
        assert!(
            method_error("3 foo")
                .message
                .contains("method pattern expected")
        );
        assert!(
            method_error("foo: bar: baz")
                .message
                .contains("argument name expected")
        );
        assert!(
            method_error("foo: 3")
                .message
                .contains("argument name expected")
        );
        assert!(
            method_error("+ 3")
                .message
                .contains("argument name expected")
        );
        assert!(
            method_error("at: self")
                .message
                .contains("reserved word 'self'")
        );
    }

    #[test]
    fn temporaries_and_pragmas_in_either_order() {
        let m = method("foo | a b | <primitive: 60> <foo> ^ a");
        let names: Vec<_> = m.temporaries.iter().map(|t| t.name()).collect();
        assert_eq!(names, ["a", "b"]);
        assert_eq!(m.pragmas.len(), 2);
        assert_eq!(m.pragmas[0].selector, "primitive:");
        assert_eq!(m.pragmas[0].arguments, vec![integer("60", 60)]);
        assert_eq!(
            m.pragmas[0]
                .span
                .slice("foo | a b | <primitive: 60> <foo> ^ a"),
            "<primitive: 60>"
        );
        assert_eq!(m.pragmas[1].selector, "foo");
        assert!(m.pragmas[1].arguments.is_empty());

        let m = method("foo <primitive: 'name' module: 'm' error: ec> | x | ^ x");
        assert_eq!(m.pragmas[0].selector, "primitive:module:error:");
        assert_eq!(
            m.pragmas[0].arguments,
            vec![
                Literal::String("name".into()),
                Literal::String("m".into()),
                symbol("ec")
            ]
        );
        assert_eq!(m.temporaries[0].name(), "x");

        let m = method("foo <foo: #(a b) bar: -1> < + 3> <x: true y: nil z: $a w: #[1]> ^ nil");
        assert_eq!(
            m.pragmas[0].arguments[0],
            Literal::Array(vec![symbol("a"), symbol("b")])
        );
        assert_eq!(m.pragmas[0].arguments[1], integer("-1", -1));
        assert_eq!(
            (m.pragmas[1].selector.as_str(), &m.pragmas[1].arguments),
            ("+", &vec![integer("3", 3)])
        );
        assert_eq!(
            m.pragmas[2].arguments,
            vec![
                Literal::True,
                Literal::Nil,
                Literal::Character('a'),
                Literal::ByteArray(vec![1])
            ]
        );

        let m = method("foo || ^ 1");
        assert!(m.temporaries.is_empty());

        assert!(
            method_error("foo | a")
                .message
                .contains("'|' expected to close temporaries")
        );
        assert!(
            method_error("foo | 3 |")
                .message
                .contains("'|' expected to close temporaries")
        );
        assert!(
            method_error("foo | self |")
                .message
                .contains("reserved word")
        );
        assert!(
            method_error("foo <primitive: 60")
                .message
                .contains("'>' expected")
        );
        assert!(
            method_error("foo <foo: bar>")
                .message
                .contains("literal expected as pragma argument")
        );
        assert!(
            method_error("foo <3>")
                .message
                .contains("pragma selector expected")
        );
        assert!(
            method_error("foo < >")
                .message
                .contains("pragma selector expected")
        );
        assert!(
            method_error("foo <>")
                .message
                .contains("expression expected, found binary selector '<>'")
        );
        // Pragmas are not allowed once statements have started.
        assert!(
            method_error("foo ^ 1. <foo>")
                .message
                .contains("expression expected")
        );
        assert!(
            method_error("foo x. <foo>")
                .message
                .contains("expression expected")
        );
    }

    /// Renders a temporaries list as `name`, `var name` or `name := <initialiser>`.
    fn render_temporaries(temporaries: &[Temporary]) -> Vec<String> {
        temporaries
            .iter()
            .map(|t| match &t.form {
                TemporaryForm::Plain => t.name().to_string(),
                TemporaryForm::Var { .. } => format!("var {}", t.name()),
                TemporaryForm::Initialised { initialiser } => {
                    format!("{} := {}", t.name(), render(initialiser))
                }
            })
            .collect()
    }

    /// Parser goldens for the declaration forms of ADR-012 §1.
    #[test]
    fn temporaries_declaration_forms() {
        let cases: &[(&str, &[&str])] = &[
            ("foo | a b | ^ a", &["a", "b"]),
            ("foo | var a | ^ a", &["var a"]),
            (
                "foo | count := 0  var total  item | ^ item",
                &["count := 0", "var total", "item"],
            ),
            (
                "foo | a := -1 b := 1.5 c := $x d := 'it''s' e := #sym f := #(1 2) g := #[3] h := nil | ^ a",
                &[
                    "a := -1",
                    "b := 1.5",
                    "c := $x",
                    "d := 'it's'",
                    "e := #sym",
                    "f := #(2)",
                    "g := #[1]",
                    "h := nil",
                ],
            ),
            (
                "foo | a := x b := self c := thisContext | ^ a",
                &["a := x", "b := self", "c := thisContext"],
            ),
            (
                "foo | a := [ :e | e ] b := { 1. 2 } c := (x foo: 1) d := (1 + 2) | ^ a",
                &[
                    "a := [1 args, 0 temps, 1 stmts]",
                    "b := {2}",
                    "c := (x foo: 1)",
                    "d := (1 + 2)",
                ],
            ),
            // `var` is a marker only when an identifier follows inside the bar.
            ("foo | var | ^ var", &["var"]),
            ("foo | var := 3 | ^ var", &["var := 3"]),
            ("foo | var var | ^ var", &["var var"]),
            ("foo | x var | ^ x", &["x", "var"]),
            // The initialiser is a primary: the next identifier starts a declaration.
            ("foo | x := self foo | ^ x", &["x := self", "foo"]),
            (
                "foo | x := 3 var y z := y | ^ x",
                &["x := 3", "var y", "z := y"],
            ),
        ];
        for (source, expected) in cases {
            let m = method(source);
            assert_eq!(render_temporaries(&m.temporaries), *expected, "{source}");
        }
        // Outside a temporaries bar `var` is an ordinary identifier.
        assert_eq!(render(&expression("var := var foo")), "(var := (var foo))");
        // Blocks and doits take the same forms, `||` included.
        let e = expression("[ :a | | b := a var c | c := b. c ]");
        let Expression::Block(block) = &e else {
            panic!("{e:?}")
        };
        assert_eq!(render_temporaries(&block.temporaries), ["b := a", "var c"]);
        let e = expression("[ :a || b := (a + 1) | b ]");
        let Expression::Block(block) = &e else {
            panic!("{e:?}")
        };
        assert_eq!(render_temporaries(&block.temporaries), ["b := (a + 1)"]);
        let doit = parse_doit("| x := 3 var y | y := x. y + 1").unwrap();
        assert_eq!(render_temporaries(&doit.temporaries), ["x := 3", "var y"]);
        assert_eq!(doit.statements.len(), 2);
    }

    #[test]
    fn temporaries_declaration_spans() {
        let src = "foo | a var b c := (1 + 2) | ^ a";
        let m = method(src);
        assert_eq!(m.temporaries[0].span.slice(src), "a");
        assert_eq!(m.temporaries[0].variable.span.slice(src), "a");
        assert_eq!(m.temporaries[1].span.slice(src), "var b");
        assert_eq!(m.temporaries[1].variable.span.slice(src), "b");
        let TemporaryForm::Var { marker } = m.temporaries[1].form else {
            panic!("{:?}", m.temporaries[1])
        };
        assert_eq!(marker.slice(src), "var");
        assert_eq!(m.temporaries[2].span.slice(src), "c := (1 + 2)");
        assert_eq!(
            m.temporaries[2].initialiser().map(|e| e.span().slice(src)),
            Some("(1 + 2)")
        );
        assert_eq!(m.temporaries[0].initialiser(), None);
        assert_eq!(m.statements.len(), 1);
    }

    #[test]
    fn temporaries_declaration_errors() {
        let hint = "an initialiser is a literal, a variable, a block or a parenthesised expression";
        for source in [
            "foo | x := 3 + 4 | ^ x",
            "foo | x := y foo: 3 | ^ x",
            "foo | x := 3. y | ^ x",
            "foo | x := 3 || ^ x",
        ] {
            let error = method_error(source);
            assert!(error.message.contains(hint), "{source}: {}", error.message);
        }
        assert_eq!(
            method_error("foo | x := 3 + 4 | ^ x")
                .span
                .slice("foo | x := 3 + 4 | ^ x"),
            "+"
        );
        let error = method_error("foo | var x := 3 | ^ x");
        assert!(
            error.message.contains("a 'var' cell takes no initialiser"),
            "{}",
            error.message
        );
        assert!(
            method_error("foo | x := | ^ x")
                .message
                .contains("expression expected, found binary selector '|'")
        );
        assert!(
            method_error("foo | x := ^ 3 | ^ x")
                .message
                .contains("unexpected '^'")
        );
        assert!(
            method_error("foo | var self | ^ 1")
                .message
                .contains("reserved word 'self'")
        );
        assert!(
            method_error("foo | self := 3 | ^ 1")
                .message
                .contains("reserved word 'self'")
        );
        assert!(
            method_error("foo | x := 3").message.contains(
                "'|' or a declaration expected after the initialiser, found end of input"
            )
        );
        assert!(
            expression_error("[ :a | | b := a + 1 | b ]")
                .message
                .contains(hint)
        );
    }

    #[test]
    fn precedence_unary_binary_keyword() {
        assert_eq!(render(&expression("a foo bar")), "((a foo) bar)");
        assert_eq!(render(&expression("a + b * c")), "((a + b) * c)");
        assert_eq!(render(&expression("a foo + b bar")), "((a foo) + (b bar))");
        assert_eq!(
            render(&expression("a at: b + c put: d foo")),
            "(a at:put: (b + c) (d foo))"
        );
        assert_eq!(render(&expression("a at: (b at: c)")), "(a at: (b at: c))");
        assert_eq!(render(&expression("(a foo: b) bar")), "((a foo: b) bar)");
        assert_eq!(render(&expression("a -> b , c")), "((a -> b) , c)");
        assert_eq!(render(&expression("a <= b | c")), "((a <= b) | c)");
        assert_eq!(render(&expression("x := y := 3")), "(x := (y := 3))");
        assert_eq!(render(&expression("x := a foo: b")), "(x := (a foo: b))");
        assert_eq!(render(&expression("(x := 3) + 1")), "((x := 3) + 1)");
    }

    #[test]
    fn negative_numbers_versus_binary_minus() {
        assert_eq!(render(&expression("3-4")), "(3 - 4)");
        assert_eq!(render(&expression("3 -4")), "(3 - 4)");
        assert_eq!(render(&expression("3 - 4")), "(3 - 4)");
        assert_eq!(render(&expression("3 - -4")), "(3 - -4)");
        assert_eq!(render(&expression("3--4")), "(3 -- 4)");
        assert_eq!(render(&expression("x-1")), "(x - 1)");
        assert_eq!(render(&expression("x - -1 abs")), "(x - (-1 abs))");
        assert_eq!(render(&expression("-1 abs")), "(-1 abs)");
        assert_eq!(render(&expression("x := -1.5e2")), "(x := -1.5e2)");
        assert_eq!(render(&expression("x at: -1")), "(x at: -1)");
        assert_eq!(render(&expression("x+-1")), "(x +- 1)");
        assert_eq!(render(&expression("x + -1")), "(x + -1)");
        assert_eq!(literal("-16r8000"), integer("-16r8000", -32768));
        assert_eq!(
            literal("-3s2"),
            Literal::ScaledDecimal {
                text: "-3s2".into(),
                scale: 2
            }
        );
        let e = expression("-42");
        assert_eq!(e.span(), Span::new(0, 3));
        assert!(
            expression_error("- 4")
                .message
                .contains("expression expected")
        );
        assert!(
            expression_error("3 - - 4")
                .message
                .contains("expression expected")
        );
        assert!(
            expression_error("x := -y")
                .message
                .contains("expression expected")
        );
    }

    #[test]
    fn literals() {
        assert_eq!(literal("42"), integer("42", 42));
        assert_eq!(literal("16rFF"), integer("16rFF", 255));
        assert_eq!(literal("1e3"), integer("1e3", 1000));
        assert_eq!(
            literal("123456789012345678901234567890"),
            Literal::Integer {
                text: "123456789012345678901234567890".into(),
                value: None
            }
        );
        assert_eq!(
            literal("1.5"),
            Literal::Float {
                text: "1.5".into(),
                value: 1.5
            }
        );
        assert_eq!(
            literal("1.0e-5"),
            Literal::Float {
                text: "1.0e-5".into(),
                value: 1.0e-5
            }
        );
        assert_eq!(
            literal("1e-3"),
            Literal::Float {
                text: "1e-3".into(),
                value: 1e-3
            }
        );
        assert_eq!(
            literal("2r1.1e2"),
            Literal::Float {
                text: "2r1.1e2".into(),
                value: 6.0
            }
        );
        assert_eq!(
            literal("1.5s2"),
            Literal::ScaledDecimal {
                text: "1.5s2".into(),
                scale: 2
            }
        );
        assert_eq!(
            literal("3s"),
            Literal::ScaledDecimal {
                text: "3s".into(),
                scale: 0
            }
        );
        assert_eq!(literal("'it''s'"), Literal::String("it's".into()));
        assert_eq!(literal("''"), Literal::String(String::new()));
        assert_eq!(literal("#foo"), symbol("foo"));
        assert_eq!(literal("#foo:bar:"), symbol("foo:bar:"));
        assert_eq!(literal("#+"), symbol("+"));
        assert_eq!(literal("#'hello world'"), symbol("hello world"));
        assert_eq!(literal("#'it''s'"), symbol("it's"));
        assert_eq!(literal("##foo"), symbol("foo"));
        assert_eq!(literal("###'x y'"), symbol("x y"));
        assert_eq!(literal("$a"), Literal::Character('a'));
        assert_eq!(literal("$ "), Literal::Character(' '));
        assert_eq!(literal("$'"), Literal::Character('\''));
        assert_eq!(literal("$é"), Literal::Character('é'));
        assert_eq!(literal("nil"), Literal::Nil);
        assert_eq!(literal("true"), Literal::True);
        assert_eq!(literal("false"), Literal::False);
        assert_eq!(
            literal("#[1 2 255 16rFF]"),
            Literal::ByteArray(vec![1, 2, 255, 255])
        );
        assert_eq!(literal("#[]"), Literal::ByteArray(vec![]));
        assert!(
            expression_error("#[256]")
                .message
                .contains("between 0 and 255")
        );
        assert!(
            expression_error("#[-1]")
                .message
                .contains("between 0 and 255")
        );
        assert!(
            expression_error("#[1.5]")
                .message
                .contains("between 0 and 255")
        );
        assert!(expression_error("#[1 2").message.contains("']' expected"));
    }

    #[test]
    fn literal_arrays_follow_smalltalk_80_rules() {
        assert_eq!(
            literal(
                "#(1 $a 'x' foo #bar (1 2) #(3) true false nil #[1 2] foo: at:put: a:b + -5 1.5)"
            ),
            Literal::Array(vec![
                integer("1", 1),
                Literal::Character('a'),
                Literal::String("x".into()),
                symbol("foo"),
                symbol("bar"),
                Literal::Array(vec![integer("1", 1), integer("2", 2)]),
                Literal::Array(vec![integer("3", 3)]),
                Literal::True,
                Literal::False,
                Literal::Nil,
                Literal::ByteArray(vec![1, 2]),
                symbol("foo:"),
                symbol("at:put:"),
                symbol("a:b"),
                symbol("+"),
                integer("-5", -5),
                Literal::Float {
                    text: "1.5".into(),
                    value: 1.5
                },
            ])
        );
        assert_eq!(
            literal("#(((1)) ())"),
            Literal::Array(vec![
                Literal::Array(vec![Literal::Array(vec![integer("1", 1)])]),
                Literal::Array(vec![]),
            ])
        );
        // `-` not adjacent to a number is the symbol #-.
        assert_eq!(
            literal("#(1 - 2)"),
            Literal::Array(vec![integer("1", 1), symbol("-"), integer("2", 2)])
        );
        // Pharo tolerance: punctuation becomes symbols (FFI descriptors).
        assert_eq!(
            literal("#( double x; double y; )"),
            Literal::Array(vec![
                symbol("double"),
                symbol("x"),
                symbol(";"),
                symbol("double"),
                symbol("y"),
                symbol(";")
            ])
        );
        assert_eq!(
            literal("#(. ^ : := [ ] { })").to_owned(),
            Literal::Array(
                [".", "^", ":", ":=", "[", "]", "{", "}"]
                    .iter()
                    .map(|s| symbol(s))
                    .collect()
            )
        );
        assert!(
            expression_error("#(1 2")
                .message
                .contains("')' expected to close literal array")
        );
        assert!(
            expression_error("#(1 'x")
                .message
                .contains("unterminated string")
        );
    }

    #[test]
    fn blocks() {
        let e = expression("[ :a :b | | t | t := a + b. t ]");
        let Expression::Block(block) = &e else {
            panic!("{e:?}")
        };
        let args: Vec<_> = block.arguments.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(args, ["a", "b"]);
        assert_eq!(block.temporaries[0].name(), "t");
        assert_eq!(block.statements.len(), 2);
        assert_eq!(block.span, Span::new(0, 31));

        assert_eq!(render(&expression("[]")), "[0 args, 0 temps, 0 stmts]");
        assert_eq!(
            render(&expression("[ | t | ]")),
            "[0 args, 1 temps, 0 stmts]"
        );
        assert_eq!(render(&expression("[:x]")), "[1 args, 0 temps, 0 stmts]");
        assert_eq!(render(&expression("[:x | ]")), "[1 args, 0 temps, 0 stmts]");
        assert_eq!(
            render(&expression("[:x || t | t]")),
            "[1 args, 1 temps, 1 stmts]"
        );
        assert_eq!(
            render(&expression("[:x | x | 1]")),
            "[1 args, 0 temps, 1 stmts]"
        );
        assert_eq!(render(&expression("[ ^ 1 ]")), "[0 args, 0 temps, 1 stmts]");
        assert_eq!(
            render(&expression("[ 1. 2. ]")),
            "[0 args, 0 temps, 2 stmts]"
        );
        let e = expression("[ :x | ^ x ]");
        let Expression::Block(block) = &e else {
            panic!("{e:?}")
        };
        assert!(matches!(block.statements[0], Statement::Return { .. }));

        assert!(
            expression_error("[ :x x ]")
                .message
                .contains("'|' expected after block parameters")
        );
        assert!(
            expression_error("[ :self | ]")
                .message
                .contains("reserved word 'self'")
        );
        assert!(
            expression_error("[ : | ]")
                .message
                .contains("block parameter name expected")
        );
        assert!(
            expression_error("[ 1")
                .message
                .contains("']' expected to close block opened at line 1, column 1")
        );
        assert!(expression_error("[ 1 )").message.contains("unmatched ')'"));
        assert!(
            expression_error("x foo: :y")
                .message
                .contains("unexpected ':'")
        );
    }

    #[test]
    fn cascades() {
        assert_eq!(
            render(&expression(
                "Transcript show: 'a'; cr; nextPutAll: 'b'; + 1"
            )),
            "(Transcript; show: 'a'; cr; nextPutAll: 'b'; + 1)"
        );
        assert_eq!(render(&expression("a foo bar; baz")), "((a foo); bar; baz)");
        assert_eq!(render(&expression("a foo; -1")), "(a; foo; - 1)");
        assert_eq!(render(&expression("super foo; bar")), "(super; foo; bar)");
        let e = expression("x foo: 1 bar: 2; baz");
        let Expression::Cascade {
            receiver,
            messages,
            span,
        } = &e
        else {
            panic!("{e:?}")
        };
        assert_eq!(**receiver, variable("x", 0));
        assert_eq!(
            messages[0].span.slice("x foo: 1 bar: 2; baz"),
            "foo: 1 bar: 2"
        );
        assert_eq!(messages[0].kind, MessageKind::Keyword);
        assert_eq!(messages[1].span.slice("x foo: 1 bar: 2; baz"), "baz");
        assert_eq!(messages[1].kind, MessageKind::Unary);
        assert_eq!(*span, Span::new(0, 20));

        assert!(
            expression_error("3; foo")
                .message
                .contains("cascade receiver must be a message send")
        );
        assert!(
            expression_error("x; foo")
                .message
                .contains("cascade receiver must be a message send")
        );
        assert!(
            expression_error("x foo;")
                .message
                .contains("message expected after ';'")
        );
        assert!(
            expression_error("x foo; 3")
                .message
                .contains("message expected after ';'")
        );
        assert!(
            expression_error("x foo; nil")
                .message
                .contains("message expected after ';'")
        );
        assert!(
            expression_error("x foo; ^ 1")
                .message
                .contains("message expected after ';'")
        );
    }

    #[test]
    fn statements_returns_and_doits() {
        let m = method("foo\r\t| a |\r\ta := 1.\r\t^ a + 1");
        assert_eq!(m.statements.len(), 2);
        assert!(matches!(m.statements[1], Statement::Return { .. }));
        assert_eq!(
            m.statements[1]
                .span()
                .slice("foo\r\t| a |\r\ta := 1.\r\t^ a + 1"),
            "^ a + 1"
        );

        let doit = parse_doit("| x | x := 3. x + 4.").unwrap();
        assert_eq!(doit.temporaries[0].name(), "x");
        assert_eq!(doit.statements.len(), 2);
        assert_eq!(doit.span, Span::new(0, 20));
        assert!(parse_doit("").unwrap().statements.is_empty());
        assert!(
            parse_doit("\"only a comment\"")
                .unwrap()
                .statements
                .is_empty()
        );
        assert_eq!(parse_doit("\"only a comment\"").unwrap().comments.len(), 1);
        assert_eq!(parse_expressions("^ thisContext").unwrap().len(), 1);
        assert_eq!(parse_expressions("a. b.. c. .").unwrap().len(), 3);
        assert_eq!(parse_expressions(". a").unwrap().len(), 1);
        assert_eq!(
            render(&expression("thisContext sender")),
            "(thisContext sender)"
        );
        // Pharo tolerances: literal words as unary selectors, statements after a return.
        assert_eq!(
            render(&expression("RBCondition true")),
            "(RBCondition true)"
        );
        assert_eq!(render(&expression("x nil foo")), "((x nil) foo)");
        assert_eq!(method("foo ^ 1. 2").statements.len(), 2);
        assert_eq!(
            render(&expression("[ ^ 1. 2 ]")),
            "[0 args, 0 temps, 2 stmts]"
        );

        assert!(
            method_error("foo ^")
                .message
                .contains("expression expected, found end of input")
        );
        assert!(method_error("foo ^ ^ 1").message.contains("unexpected '^'"));
        assert!(
            method_error("foo x y: 1 3")
                .message
                .contains("expected '.' or end of input after statement, found number '3'")
        );
        assert!(
            method_error("foo x y: 1 'str'")
                .message
                .contains("found string literal")
        );
        assert!(method_error("foo x ]").message.contains("unmatched ']'"));
        assert!(method_error("foo x }").message.contains("unmatched '}'"));
        assert!(
            method_error("foo ]")
                .message
                .contains("expression expected, found ']'")
        );
        assert!(
            method_error("foo (1 + 2")
                .message
                .contains("')' expected to close parenthesis")
        );
        assert!(
            method_error("foo x :=")
                .message
                .contains("expression expected")
        );
        assert!(
            method_error("foo x foo:")
                .message
                .contains("expression expected")
        );
    }

    #[test]
    fn assignment_targets() {
        assert_eq!(render(&expression("x:=3")), "(x := 3)");
        assert!(
            expression_error("3 := 4")
                .message
                .contains("invalid assignment target")
        );
        assert_eq!(expression_error("3 := 4").span, Span::new(0, 1));
        assert!(
            expression_error("nil := 4")
                .message
                .contains("cannot assign to reserved word 'nil'")
        );
        assert!(
            expression_error("x foo := 4")
                .message
                .contains("invalid assignment target")
        );
        assert!(
            expression_error("self := 4")
                .message
                .contains("cannot assign to reserved word 'self'")
        );
        assert!(
            expression_error("thisContext := 4")
                .message
                .contains("cannot assign to reserved word")
        );
        assert!(
            expression_error(":= 4")
                .message
                .contains("variable expected before ':='")
        );
        assert!(
            expression_error("x := ")
                .message
                .contains("expression expected, found end of input")
        );
    }

    #[test]
    fn brace_arrays() {
        assert_eq!(render(&expression("{}")), "{0}");
        assert_eq!(render(&expression("{1. 2 + 3. x foo: 4.}")), "{3}");
        assert_eq!(render(&expression("{1. {2}}")), "{2}");
        let e = expression("{ 1 . 2 }");
        assert_eq!(e.span(), Span::new(0, 9));
        assert!(
            expression_error("{1")
                .message
                .contains("'}' expected to close brace array")
        );
        assert!(
            expression_error("{1 2}")
                .message
                .contains("expected '.' or '}' after statement")
        );
        let Expression::BraceArray { elements, .. } = expression("{ 1. ^ 2 }") else {
            panic!()
        };
        assert!(matches!(elements[1], Statement::Return { .. }));
    }

    #[test]
    fn comments_in_odd_places() {
        let src = "foo: \"c1\" x \"c2\" | \"c3\" t \"c4\" | \"c5\" <primitive: \"c6\" 1> ^ \"c7\" x \"c8\" foo: \"c9\" t \"c10\"";
        let m = method(src);
        assert_eq!(m.comments.len(), 10);
        assert_eq!(m.comments[0].slice(src), "\"c1\"");
        assert_eq!(m.comments[9].slice(src), "\"c10\"");
        assert_eq!(m.selector, "foo:");
        assert_eq!(m.temporaries.len(), 1);
        assert_eq!(m.pragmas.len(), 1);
        assert_eq!(m.span, Span::new(0, src.len() - 6));
        let e = expression("#(1 \"two\" 3) \"c\"");
        assert_eq!(e.span(), Span::new(0, 12));
        assert!(
            method_error("foo \"unterminated")
                .message
                .contains("unterminated comment")
        );
    }

    #[test]
    fn parenthesised_spans_include_the_parentheses() {
        let e = expression("(x)");
        assert_eq!(e.span(), Span::new(0, 3));
        let e = expression("(a + b) * c");
        let Expression::Send { receiver, .. } = &e else {
            panic!()
        };
        assert_eq!(receiver.span(), Span::new(0, 7));
        assert_eq!(e.span(), Span::new(0, 11));
    }

    #[test]
    fn errors_carry_useful_positions() {
        let src = "foo\r\t| a |\r\ta := [ :x | x + ].\r\t^ a";
        let err = method_error(src);
        assert_eq!(err.span.line_column(src), (3, 18));
        assert!(
            err.describe(src)
                .starts_with("3:18: expression expected, found ']'"),
            "{}",
            err.describe(src)
        );
        let err = expression_error("x foo: 'unterminated");
        assert_eq!(err.span, Span::new(7, 20));
        let err = expression_error("x ` y");
        assert_eq!(err.span, Span::new(2, 3));
        assert!(err.message.contains("unexpected character '`'"));
        assert_eq!(render(&expression("x != y")), "(x != y)");
    }

    #[test]
    fn full_method_shape() {
        let src = "between: min and: max\r\t\"Answer whether the receiver is in range.\"\r\t<primitive: 1>\r\t| ok |\r\tok := min <= self and: [ self <= max ].\r\tok ifTrue: [ ^ true ].\r\t^ false";
        let m = method(src);
        assert_eq!(m.selector, "between:and:");
        assert_eq!(m.arguments.len(), 2);
        assert_eq!(m.pragmas.len(), 1);
        assert_eq!(m.temporaries.len(), 1);
        assert_eq!(m.statements.len(), 3);
        assert_eq!(m.comments.len(), 1);
        assert_eq!(m.span, Span::new(0, src.len()));
        let Statement::Expression(Expression::Send {
            kind,
            selector,
            arguments,
            ..
        }) = &m.statements[1]
        else {
            panic!()
        };
        assert_eq!(
            (kind, selector.as_str(), arguments.len()),
            (&MessageKind::Keyword, "ifTrue:", 1)
        );
    }

    #[test]
    fn random_input_never_panics() {
        let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let alphabet: &[u8] = b"\"'#()[]{}:=^.;$ |<>+-*/\\~@%&?,abcxyzAZ_0123456789ers \t\r\n!";
        for i in 0..10_000 {
            let len = (next() % 64) as usize;
            let bytes: Vec<u8> = (0..len)
                .map(|_| {
                    let r = next();
                    if i % 2 == 0 {
                        alphabet[(r % alphabet.len() as u64) as usize]
                    } else {
                        (r & 0xff) as u8
                    }
                })
                .collect();
            let text = String::from_utf8_lossy(&bytes);
            let _ = parse_method(&text);
            let _ = parse_expressions(&text);
        }
    }
}
