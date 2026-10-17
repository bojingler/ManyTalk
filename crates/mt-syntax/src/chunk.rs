//! Reader for the Squeak/Pharo chunk format (`.sources` and `.changes` files).
//!
//! A chunk is text terminated by `!`; a literal `!` is written `!!`. A chunk that follows a
//! `!` *prefix* is a reader expression: `ClassName methodsFor: 'category' stamp: '...'`
//! (also `ClassName class methodsFor:` and `ClassName classTrait methodsFor:`) introduces
//! method-source chunks up to an empty chunk (`! !`), and `ClassName commentStamp: '...'`
//! (optionally `prior: 0`) introduces exactly one class-comment chunk. Everything else — the
//! header comment at the start of a file, class definitions, doits, unknown reader
//! expressions — is yielded as [`Chunk::Other`].
//!
//! The reader works on bytes and converts each chunk with
//! [`String::from_utf8_lossy`], so Latin-1 or damaged files never fail to read. This module
//! exists for the acceptance test; the corpus itself is Tonel (ADR-004).

/// One item read from a chunk-format file; offsets are byte offsets into the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Chunk {
    /// A method definition belonging to a `methodsFor:` section.
    Method {
        /// The class named in the section header.
        class_name: String,
        /// Whether the section is for the class side (`Foo class` or `Foo classTrait`).
        is_meta: bool,
        /// The method category.
        category: String,
        /// The method source, with `!!` unescaped.
        source: String,
        /// Byte offset of the source in the file.
        offset: usize,
    },
    /// A class comment introduced by `commentStamp:`.
    ClassComment {
        /// The class named in the header.
        class_name: String,
        /// The comment text.
        comment: String,
        /// Byte offset of the comment in the file.
        offset: usize,
    },
    /// Any other chunk: header comment, class definition, doit, unrecognised reader.
    Other {
        /// The chunk text, with `!!` unescaped.
        source: String,
        /// Byte offset of the chunk in the file.
        offset: usize,
    },
}

#[derive(Debug)]
struct Section {
    class_name: String,
    is_meta: bool,
    category: String,
}

enum Header {
    MethodsFor(Section),
    CommentStamp(String),
    Unknown,
}

/// An iterator over the chunks of a file.
#[derive(Debug)]
pub struct ChunkReader<'a> {
    bytes: &'a [u8],
    pos: usize,
    section: Option<Section>,
}

impl<'a> ChunkReader<'a> {
    /// Creates a reader over the bytes of a chunk-format file.
    pub fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            pos: 0,
            section: None,
        }
    }

    /// The byte offset of the next unread byte.
    pub fn position(&self) -> usize {
        self.pos
    }

    fn skip_separators(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    /// Skips separators, then reads up to and over the next unescaped `!` (or the end of the
    /// file), unescaping `!!`. Returns `None` only when no byte is left at all.
    fn read_chunk(&mut self) -> Option<(String, usize)> {
        self.skip_separators();
        if self.pos >= self.bytes.len() {
            return None;
        }
        let start = self.pos;
        let mut out: Vec<u8> = Vec::new();
        let mut segment_start = start;
        while self.pos < self.bytes.len() {
            if self.bytes[self.pos] == b'!' {
                out.extend_from_slice(&self.bytes[segment_start..self.pos]);
                if self.bytes.get(self.pos + 1) == Some(&b'!') {
                    out.push(b'!');
                    self.pos += 2;
                    segment_start = self.pos;
                    continue;
                }
                self.pos += 1;
                return Some((String::from_utf8_lossy(&out).into_owned(), start));
            }
            self.pos += 1;
        }
        out.extend_from_slice(&self.bytes[segment_start..self.pos]);
        Some((String::from_utf8_lossy(&out).into_owned(), start))
    }
}

impl Iterator for ChunkReader<'_> {
    type Item = Chunk;

    fn next(&mut self) -> Option<Chunk> {
        loop {
            if self.section.is_some() {
                let (source, offset) = self.read_chunk()?;
                if source.trim().is_empty() {
                    self.section = None;
                    continue;
                }
                let section = self.section.as_ref()?;
                return Some(Chunk::Method {
                    class_name: section.class_name.clone(),
                    is_meta: section.is_meta,
                    category: section.category.clone(),
                    source,
                    offset,
                });
            }
            self.skip_separators();
            if self.pos >= self.bytes.len() {
                return None;
            }
            if self.bytes[self.pos] == b'!' {
                self.pos += 1;
                let (header, offset) = self.read_chunk()?;
                if header.trim().is_empty() {
                    continue;
                }
                match parse_header(&header) {
                    Header::MethodsFor(section) => self.section = Some(section),
                    Header::CommentStamp(class_name) => {
                        let (comment, offset) = self.read_chunk()?;
                        return Some(Chunk::ClassComment {
                            class_name,
                            comment,
                            offset,
                        });
                    }
                    Header::Unknown => {
                        return Some(Chunk::Other {
                            source: header,
                            offset,
                        });
                    }
                }
            } else {
                let (source, offset) = self.read_chunk()?;
                if !source.trim().is_empty() {
                    return Some(Chunk::Other { source, offset });
                }
            }
        }
    }
}

/// Splits a header expression into words and quoted strings (quotes removed, `''` resolved).
fn header_words(header: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut chars = header.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
        } else if c == '\'' {
            chars.next();
            let mut text = String::new();
            loop {
                match chars.next() {
                    Some('\'') if chars.peek() == Some(&'\'') => {
                        chars.next();
                        text.push('\'');
                    }
                    Some('\'') | None => break,
                    Some(other) => text.push(other),
                }
            }
            words.push(text);
        } else {
            let mut word = String::new();
            while let Some(&c) = chars.peek() {
                if c.is_whitespace() || c == '\'' {
                    break;
                }
                word.push(c);
                chars.next();
            }
            words.push(word);
        }
    }
    words
}

fn parse_header(header: &str) -> Header {
    let words = header_words(header);
    let Some(class_name) = words.first() else {
        return Header::Unknown;
    };
    if class_name.is_empty() || !class_name.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return Header::Unknown;
    }
    let (is_meta, rest) = match words.get(1).map(String::as_str) {
        Some("class" | "classTrait") => (true, &words[2..]),
        _ => (false, &words[1..]),
    };
    match (rest.first().map(String::as_str), rest.get(1)) {
        (Some("methodsFor:"), Some(category)) => Header::MethodsFor(Section {
            class_name: class_name.clone(),
            is_meta,
            category: category.clone(),
        }),
        (Some("commentStamp:"), _) => Header::CommentStamp(class_name.clone()),
        _ => Header::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Vec<Chunk> {
        ChunkReader::new(text.as_bytes()).collect()
    }

    #[test]
    fn reads_method_sections_and_comments() {
        let text = "'header comment'!\r\
            Object subclass: #Foo\r\tinstanceVariableNames: ''!\r\
            !Foo commentStamp: 'ts 1/1/2026' prior: 0!\rA Foo says !!hello!!.!\r\
            !Foo methodsFor: 'accessing' stamp: 'ts 1/1/2026 12:00'!\r\
            bar\r\t^ 'bar!!'! !\r\r\
            !Foo class methodsFor: 'instance creation'!\rnew\r\t^ super new init!\rinit\r\t^ self! !\r\
            !Foo classTrait methodsFor: 'x'!\rt ^ 1! !\r\
            !Foo reorganize!\r('accessing' bar)!\r\
            Foo initialize!\r";
        let chunks = read(text);
        let method =
            |class_name: &str, is_meta: bool, category: &str, source: &str| Chunk::Method {
                class_name: class_name.into(),
                is_meta,
                category: category.into(),
                source: source.into(),
                offset: 0,
            };
        let other = |source: &str| Chunk::Other {
            source: source.into(),
            offset: 0,
        };
        let without_offsets: Vec<Chunk> = chunks
            .iter()
            .cloned()
            .map(|chunk| match chunk {
                Chunk::Method {
                    class_name,
                    is_meta,
                    category,
                    source,
                    ..
                } => Chunk::Method {
                    class_name,
                    is_meta,
                    category,
                    source,
                    offset: 0,
                },
                Chunk::ClassComment {
                    class_name,
                    comment,
                    ..
                } => Chunk::ClassComment {
                    class_name,
                    comment,
                    offset: 0,
                },
                Chunk::Other { source, .. } => Chunk::Other { source, offset: 0 },
            })
            .collect();
        assert_eq!(
            without_offsets,
            vec![
                other("'header comment'"),
                other("Object subclass: #Foo\r\tinstanceVariableNames: ''"),
                Chunk::ClassComment {
                    class_name: "Foo".into(),
                    comment: "A Foo says !hello!.".into(),
                    offset: 0
                },
                method("Foo", false, "accessing", "bar\r\t^ 'bar!'"),
                method("Foo", true, "instance creation", "new\r\t^ super new init"),
                method("Foo", true, "instance creation", "init\r\t^ self"),
                method("Foo", true, "x", "t ^ 1"),
                other("Foo reorganize"),
                other("('accessing' bar)"),
                other("Foo initialize"),
            ]
        );
        // Every offset points at the first byte of its chunk in the file.
        for chunk in &chunks {
            let (offset, source) = match chunk {
                Chunk::Method { offset, source, .. } | Chunk::Other { offset, source } => {
                    (*offset, source)
                }
                Chunk::ClassComment {
                    offset, comment, ..
                } => (*offset, comment),
            };
            let first_word = source.split(['!', ' ', '\r', '\t']).next().unwrap();
            assert!(text[offset..].starts_with(first_word), "{chunk:?}");
        }
    }

    #[test]
    fn handles_quirks() {
        // Category strings may contain escaped quotes; a missing final `!` still yields.
        let chunks = read("!Foo methodsFor: 'drag''n''drop' stamp: ''!\rfoo ^ 1");
        assert_eq!(chunks.len(), 1);
        let Chunk::Method {
            category, source, ..
        } = &chunks[0]
        else {
            panic!("{chunks:?}")
        };
        assert_eq!(
            (category.as_str(), source.as_str()),
            ("drag'n'drop", "foo ^ 1")
        );
        // Empty input and whitespace-only input yield nothing.
        assert!(read("").is_empty());
        assert!(read("  \r\n ! ! !").is_empty());
        // Invalid UTF-8 is converted lossily rather than failing.
        let bytes = b"!Foo methodsFor: 'x'!\rfoo ^ '\xe9'! !";
        let chunks: Vec<Chunk> = ChunkReader::new(bytes).collect();
        let Chunk::Method { source, .. } = &chunks[0] else {
            panic!("{chunks:?}")
        };
        assert_eq!(source, "foo ^ '\u{fffd}'");
        // A header that is not a reader expression is just another chunk.
        let chunks = read("!'not a class' foo!\rbar!");
        assert_eq!(chunks.len(), 2);
        assert!(matches!(&chunks[0], Chunk::Other { source, .. } if source == "'not a class' foo"));
        // A `commentStamp:` header at the very end has no comment to read.
        assert_eq!(read("!Foo commentStamp: ''!").len(), 0);
        let mut reader = ChunkReader::new(b"a!b!");
        reader.next();
        assert_eq!(reader.position(), 2);
    }

    #[test]
    fn random_bytes_never_panic() {
        let mut state: u64 = 0x2545_F491_4F6C_DD1D;
        for _ in 0..2_000 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let len = (state % 48) as usize;
            let bytes: Vec<u8> = (0..len)
                .map(|i| {
                    let r = state.rotate_left((i % 61) as u32);
                    if r.is_multiple_of(3) {
                        b"! '\r\xff class methodsFor:"[(r % 24) as usize]
                    } else {
                        (r & 0xff) as u8
                    }
                })
                .collect();
            let _ = ChunkReader::new(&bytes).count();
        }
    }

    #[test]
    fn header_words_split_strings_and_words() {
        assert_eq!(
            header_words("Foo class methodsFor: 'a''b' stamp: 'x y'"),
            vec!["Foo", "class", "methodsFor:", "a'b", "stamp:", "x y"]
        );
        assert_eq!(header_words("'unterminated"), vec!["unterminated"]);
    }
}
