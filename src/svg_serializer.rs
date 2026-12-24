//! The attributes of the root of an SVG, set and written back as the PHP does it with libxml
//! (`DOMElement::setAttribute`, `DOMDocument::saveXML($element)`) — `CacheFile::applySvgOptions()` of
//! `blackcube/fileprovider`: the inline SVG of a page is the same whether the PHP or this crate renders it.
//!
//! What libxml writes, reproduced here: the root element alone, the namespace declarations first, the attributes in
//! the order of the source, an empty element as `<x/>`, the entities of the DOCTYPE left as `&name;`, the characters
//! out of ASCII of an attribute as `&#x…;` unless the source declares an encoding. What libxml refuses is refused
//! here: tags that do not match, an attribute told twice, a `&` that starts no reference, an entity nothing declares.
//!
//! `xmlparser` gives the tokens; the tree, what makes it well formed and its writing are here.
//!
//! An attribute is set as `DOMElement::setAttribute()` sets it: its name and its value stop at their first NUL, a
//! name XML does not take is refused under the name and with the message of the PHP.

use std::cmp::Ordering;

use xmlparser::{ElementEnd, StrSpan, Token, Tokenizer};

use crate::error::FileProviderError;
use crate::xml_name_characters::{NAME_CHARACTERS, NAME_START_CHARACTERS};

const ROOT_NAME: &str = "svg";

const NUL: char = '\0';

const NAMESPACE_ATTRIBUTE: &str = "xmlns";

const NAMESPACE_PREFIX: &str = "xmlns:";

const BYTE_ORDER_MARK: char = '\u{FEFF}';

const PREDEFINED_ENTITIES: [(&str, char); 5] = [("amp", '&'), ("lt", '<'), ("gt", '>'), ("quot", '"'), ("apos", '\'')];

/// Where characters are written: a text and the value of an attribute do not escape the same ones.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Text,
    Attribute,
}

/// An element being read: its attributes as they are written, in the order libxml writes them, and its children
/// already written.
struct Element {
    name: String,
    attributes: Vec<(String, String)>,
    children: String,
}

impl Element {
    fn new(name: String) -> Element {
        Element {
            name,
            attributes: Vec::new(),
            children: String::new(),
        }
    }

    /// How many namespace declarations the element holds: they stand before its other attributes.
    fn declarations(&self) -> usize {
        self.attributes
            .iter()
            .filter(|(name, _)| is_namespace_declaration(name) == true)
            .count()
    }

    fn has_attribute(&self, name: &str) -> bool {
        self.attributes.iter().any(|(known, _)| known == name)
    }

    /// An attribute of the source: a namespace declaration goes after the declarations already read, any other
    /// attribute goes last.
    fn add_attribute(&mut self, name: String, value: String) {
        match is_namespace_declaration(&name) {
            true => self.attributes.insert(self.declarations(), (name, value)),
            false => self.attributes.push((name, value)),
        }
    }

    /// `DOMElement::setAttribute()`, as it was measured: an existing attribute is replaced where it stands, a new
    /// one goes last. A namespace that is already declared is left as it is; `xmlns` on an element that declares
    /// none goes with the declarations.
    fn set_attribute(&mut self, name: &str, value: String) {
        let current = self.attributes.iter_mut().find(|(known, _)| known == name);

        match current {
            Some(attribute) if is_namespace_declaration(name) == false => attribute.1 = value,
            Some(_) => {}
            None if name == NAMESPACE_ATTRIBUTE => {
                self.attributes.insert(self.declarations(), (name.to_string(), value))
            }
            None => self.attributes.push((name.to_string(), value)),
        }
    }

    /// The element as libxml writes it.
    fn written(&self) -> String {
        let attributes: String = self
            .attributes
            .iter()
            .map(|(name, value)| format!(" {name}=\"{value}\""))
            .collect();

        match self.children.is_empty() {
            true => format!("<{}{attributes}/>", self.name),
            false => format!("<{0}{attributes}>{1}</{0}>", self.name, self.children),
        }
    }
}

/// An SVG being read, token after token.
#[derive(Default)]
struct SvgReader {
    /// Whether the declaration of the source tells an encoding.
    has_encoding: bool,
    /// The entities the DOCTYPE declares.
    entities: Vec<String>,
    /// The elements that are open, the innermost last.
    open: Vec<Element>,
    root: Option<Element>,
}

impl SvgReader {
    /// The root element of an SVG, `None` when the SVG is not well formed.
    fn read(mut self, svg: &str) -> Option<SvgReader> {
        for token in Tokenizer::from(svg.strip_prefix(BYTE_ORDER_MARK).unwrap_or(svg)) {
            self.read_token(token.ok()?)?;
        }

        match self.open.is_empty() && self.root.is_some() {
            true => Some(self),
            false => None,
        }
    }

    /// One token more; `None` on what libxml refuses.
    fn read_token(&mut self, token: Token<'_>) -> Option<()> {
        match token {
            Token::Declaration { encoding, .. } => {
                self.has_encoding = encoding.is_some();

                Some(())
            }
            Token::DtdStart { .. } | Token::EmptyDtd { .. } | Token::DtdEnd { .. } => Some(()),
            Token::EntityDeclaration { name, .. } => {
                self.entities.push(name.as_str().to_string());

                Some(())
            }
            Token::ElementStart { prefix, local, .. } => {
                self.open.push(Element::new(qualified_name(prefix, local)));

                Some(())
            }
            Token::Attribute {
                prefix, local, value, ..
            } => {
                let name = qualified_name(prefix, local);
                let value = self.written(value.as_str(), Place::Attribute)?;
                let element = self.open.last_mut()?;

                match element.has_attribute(&name) {
                    true => None,
                    false => {
                        element.add_attribute(name, value);

                        Some(())
                    }
                }
            }
            Token::ElementEnd { end, .. } => match end {
                ElementEnd::Open => Some(()),
                ElementEnd::Empty => self.close(None),
                ElementEnd::Close(prefix, local) => self.close(Some(&qualified_name(prefix, local))),
            },
            Token::Text { text } => {
                let written = self.written(text.as_str(), Place::Text)?;

                match self.open.is_empty() && text.as_str().trim().is_empty() == false {
                    true => None,
                    false => self.append(&written),
                }
            }
            Token::Cdata { text, .. } => match text.as_str().is_empty() {
                true => Some(()),
                false => self.append(&format!("<![CDATA[{}]]>", line_ends(text.as_str()))),
            },
            Token::Comment { text, .. } => self.append(&format!("<!--{}-->", line_ends(text.as_str()))),
            Token::ProcessingInstruction { target, span, .. } => {
                let instruction = span.as_str();
                let data = instruction[2 + target.as_str().len()..instruction.len() - 2]
                    .trim_start_matches([' ', '\t', '\n', '\r']);

                match data.is_empty() {
                    true => self.append(&format!("<?{}?>", target.as_str())),
                    false => self.append(&format!("<?{} {}?>", target.as_str(), line_ends(data))),
                }
            }
        }
    }

    /// Something written, under the innermost open element; what lies outside the root is not written.
    fn append(&mut self, written: &str) -> Option<()> {
        if let Some(element) = self.open.last_mut() {
            element.children.push_str(written);
        }

        Some(())
    }

    /// The innermost open element is closed — by the tag of this name when one is told — and written under its
    /// parent; the one that has no parent is the root, and a document has one root.
    fn close(&mut self, name: Option<&str>) -> Option<()> {
        let element = self.open.pop()?;

        if name.is_some_and(|name| name != element.name) == true {
            None
        } else if let Some(parent) = self.open.last_mut() {
            parent.children.push_str(&element.written());

            Some(())
        } else if self.root.is_none() == true {
            self.root = Some(element);

            Some(())
        } else {
            None
        }
    }

    /// A text or the value of an attribute of the source, as libxml writes it back: its references to characters
    /// and to the predefined entities read, the ones to the entities of the DOCTYPE left as they are, its line ends
    /// made one `\n` — a space in an attribute, as a tabulation is. `None` on a `&` that starts no reference and on
    /// an entity nothing declares.
    fn written(&self, source: &str, place: Place) -> Option<String> {
        let mut written = String::new();
        let mut rest = source;

        while let Some(character) = rest.chars().next() {
            if character == '&' {
                let end = rest.find(';')?;

                match self.referenced(&rest[1..end])? {
                    Some(referenced) => escape(referenced, place, self.has_encoding, &mut written),
                    None => written.push_str(&rest[..=end]),
                }
                rest = &rest[end + 1..];
            } else {
                let length = match rest.starts_with("\r\n") {
                    true => 2,
                    false => character.len_utf8(),
                };
                let literal = match (character, place) {
                    ('\r' | '\n' | '\t', Place::Attribute) => ' ',
                    ('\r', Place::Text) => '\n',
                    (character, _) => character,
                };

                escape(literal, place, self.has_encoding, &mut written);
                rest = &rest[length..];
            }
        }

        Some(written)
    }

    /// What a reference names: `Some(Some(character))` for a character, `Some(None)` for an entity of the DOCTYPE,
    /// `None` when nothing declares it.
    fn referenced(&self, name: &str) -> Option<Option<char>> {
        if let Some(number) = name.strip_prefix('#') {
            let code = match number.strip_prefix('x') {
                Some(hexadecimal) if hexadecimal.bytes().all(|byte| byte.is_ascii_hexdigit()) == true => {
                    u32::from_str_radix(hexadecimal, 16).ok()
                }
                None if number.bytes().all(|byte| byte.is_ascii_digit()) == true => number.parse::<u32>().ok(),
                _ => None,
            };

            code.and_then(char::from_u32)
                .filter(|character| is_xml_character(*character) == true)
                .map(Some)
        } else if let Some((_, character)) = PREDEFINED_ENTITIES.iter().find(|(known, _)| *known == name) {
            Some(Some(*character))
        } else if self.entities.iter().any(|known| known == name) == true {
            Some(None)
        } else {
            None
        }
    }
}

/// A character as libxml writes it: `&`, `<`, `>` and the carriage return escaped everywhere; in an attribute, the
/// double quote, the tabulation and the line feed too, and the characters out of ASCII as `&#x…;` when the source
/// declares no encoding.
fn escape(character: char, place: Place, has_encoding: bool, written: &mut String) {
    match (character, place) {
        ('&', _) => written.push_str("&amp;"),
        ('<', _) => written.push_str("&lt;"),
        ('>', _) => written.push_str("&gt;"),
        ('\r', _) => written.push_str("&#13;"),
        ('"', Place::Attribute) => written.push_str("&quot;"),
        ('\n', Place::Attribute) => written.push_str("&#10;"),
        ('\t', Place::Attribute) => written.push_str("&#9;"),
        (character, Place::Attribute) if character.is_ascii() == false && has_encoding == false => {
            match is_xml_character(character) {
                true => written.push_str(&format!("&#x{:X};", u32::from(character))),
                // U+FFFE and U+FFFF, that XML does not allow: libxml writes them byte after byte.
                false => {
                    for byte in character.encode_utf8(&mut [0; 4]).bytes() {
                        written.push_str(&format!("&#x{byte:X};"));
                    }
                }
            }
        }
        (character, _) => written.push(character),
    }
}

/// A name or a value told to `DOMElement::setAttribute()`, as libxml takes it: what stands before its first NUL.
fn before_nul(told: &str) -> &str {
    told.split(NUL).next().unwrap_or_default()
}

/// Whether a character is in ranges of code points told in ascending order.
fn is_among(character: char, ranges: &[(u32, u32)]) -> bool {
    let code = u32::from(character);

    ranges
        .binary_search_by(|(first, last)| match (*last < code, *first > code) {
            (true, _) => Ordering::Less,
            (_, true) => Ordering::Greater,
            _ => Ordering::Equal,
        })
        .is_ok()
}

/// The name of an attribute as `DOMElement::setAttribute()` takes it: refused when it is empty, and when it is not
/// a name of XML.
fn attribute_name(name: &str) -> Result<&str, FileProviderError> {
    let taken = before_nul(name);
    let mut characters = taken.chars();
    let starts = characters
        .next()
        .is_some_and(|character| is_among(character, &NAME_START_CHARACTERS));

    if name.is_empty() == true {
        Err(FileProviderError::empty_attribute_name())
    } else if starts == true && characters.all(|character| is_among(character, &NAME_CHARACTERS)) == true {
        Ok(taken)
    } else {
        Err(FileProviderError::invalid_attribute_name())
    }
}

/// The value an option sets, as libxml writes it: its characters as they are, none of them a reference.
fn written_value(value: &str, has_encoding: bool) -> String {
    let mut written = String::new();

    for character in value.chars() {
        escape(character, Place::Attribute, has_encoding, &mut written);
    }

    written
}

/// `prefix:local`, `local` without a prefix.
fn qualified_name(prefix: StrSpan<'_>, local: StrSpan<'_>) -> String {
    match prefix.as_str().is_empty() {
        true => local.as_str().to_string(),
        false => format!("{}:{}", prefix.as_str(), local.as_str()),
    }
}

fn is_namespace_declaration(name: &str) -> bool {
    name == NAMESPACE_ATTRIBUTE || name.starts_with(NAMESPACE_PREFIX) == true
}

/// The line ends of a source as XML reads them: `\r\n` and `\r` are one `\n`.
fn line_ends(source: &str) -> String {
    source.replace("\r\n", "\n").replace('\r', "\n")
}

/// A character XML 1.0 allows.
fn is_xml_character(character: char) -> bool {
    matches!(character, '\t' | '\n' | '\r' | '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..='\u{10FFFF}')
}

/// Set attributes on the root of an SVG. An SVG that is not well formed, or whose root is not `svg`, is returned
/// untouched: the names of its attributes are not even looked at, as the PHP sets none.
pub(crate) fn with_attributes(svg: &str, attributes: &[(&str, &str)]) -> Result<String, FileProviderError> {
    match SvgReader::default().read(svg) {
        Some(SvgReader {
            has_encoding,
            root: Some(mut root),
            ..
        }) if root.name == ROOT_NAME => {
            for (name, value) in attributes {
                root.set_attribute(attribute_name(name)?, written_value(before_nul(value), has_encoding));
            }

            Ok(root.written())
        }
        _ => Ok(svg.to_string()),
    }
}
