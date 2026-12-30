//! GUI-agnostic syntax token categories, Tree-sitter capture mapping, and Dark+ palette (`F5.1`).

/// Semantic syntax token categories emitted by Tree-sitter highlight queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyntaxToken {
    Comment,
    DocComment,
    Keyword,
    Function,
    Macro,
    Type,
    BuiltinType,
    Constructor,
    String,
    Escape,
    Number,
    Boolean,
    Constant,
    Property,
    Parameter,
    BuiltinVar,
    Attribute,
    Label,
    Operator,
    Punctuation,
}

/// GUI-agnostic visual attributes for a [`SyntaxToken`] in the dark theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TokenStyle {
    pub rgb: [u8; 3],
    pub italic: bool,
}

impl SyntaxToken {
    /// Map a Tree-sitter `@capture` name (without leading `@`) to a [`SyntaxToken`].
    pub fn from_capture_name(name: &str) -> Option<Self> {
        match name {
            "comment.documentation" => return Some(Self::DocComment),
            "function.macro" => return Some(Self::Macro),
            "type.builtin" => return Some(Self::BuiltinType),
            "variable.parameter" => return Some(Self::Parameter),
            "variable.builtin" => return Some(Self::BuiltinVar),
            "string.special.key" => return Some(Self::Property),
            "string.escape" | "escape" => return Some(Self::Escape),
            "constant.builtin" | "boolean" => return Some(Self::Boolean),
            "tag.delimiter" => return Some(Self::Punctuation),
            "tag.attribute" => return Some(Self::Attribute),
            "text.title" | "markup.heading" => return Some(Self::BuiltinVar),
            "text.literal" | "markup.raw" => return Some(Self::String),
            "text.uri" | "markup.link.url" => return Some(Self::Macro),
            "text.reference" | "markup.link" | "markup.link.label" => return Some(Self::Type),
            "text.emphasis" | "markup.italic" => return Some(Self::DocComment),
            "text.strong" | "markup.bold" => return Some(Self::Function),
            _ => {}
        }

        let prefix = name.split('.').next().unwrap_or(name);
        match prefix {
            "comment" => Some(Self::Comment),
            "keyword" => Some(Self::Keyword),
            "function" | "method" => Some(Self::Function),
            "type" | "module" | "namespace" => Some(Self::Type),
            "constructor" => Some(Self::Constructor),
            "string" => Some(Self::String),
            "number" => Some(Self::Number),
            "constant" => Some(Self::Constant),
            "property" | "field" => Some(Self::Property),
            "attribute" => Some(Self::Attribute),
            "label" => Some(Self::Label),
            "tag" => Some(Self::BuiltinVar),
            "operator" => Some(Self::Operator),
            "punctuation" | "delimiter" => Some(Self::Punctuation),
            _ => None,
        }
    }

    /// Specificity rank used as a tie-breaker when two captures cover the exact same byte range.
    pub const fn specificity(self) -> u8 {
        match self {
            Self::Punctuation | Self::Operator => 1,
            Self::String | Self::Comment => 2,
            Self::Keyword | Self::Number | Self::Boolean => 3,
            Self::Type
            | Self::Property
            | Self::Function
            | Self::Constructor
            | Self::Constant
            | Self::Parameter
            | Self::BuiltinVar
            | Self::BuiltinType
            | Self::Attribute
            | Self::Label => 4,
            Self::Macro | Self::DocComment | Self::Escape => 5,
        }
    }

    /// VS Code Dark+ / One Dark inspired dark-theme styling.
    ///
    /// Code tokens keep normal font weight so Bold remains exclusively distinctive for `Ctrl+F` matches.
    pub const fn dark_style(self) -> TokenStyle {
        match self {
            Self::Comment => TokenStyle {
                rgb: [0x6A, 0x99, 0x55],
                italic: true,
            },
            Self::DocComment => TokenStyle {
                rgb: [0x7C, 0xB3, 0x68],
                italic: true,
            },
            Self::Keyword => TokenStyle {
                rgb: [0xC5, 0x86, 0xC0],
                italic: false,
            },
            Self::Function => TokenStyle {
                rgb: [0xDC, 0xDC, 0xAA],
                italic: false,
            },
            Self::Macro => TokenStyle {
                rgb: [0x4F, 0xC1, 0xFF],
                italic: false,
            },
            Self::Type | Self::BuiltinType | Self::Constructor => TokenStyle {
                rgb: [0x4E, 0xC9, 0xB0],
                italic: false,
            },
            Self::String => TokenStyle {
                rgb: [0xCE, 0x91, 0x78],
                italic: false,
            },
            Self::Escape | Self::Attribute | Self::Label => TokenStyle {
                rgb: [0xD7, 0xBA, 0x7D],
                italic: false,
            },
            Self::Number => TokenStyle {
                rgb: [0xB5, 0xCE, 0xA8],
                italic: false,
            },
            Self::Boolean | Self::BuiltinVar => TokenStyle {
                rgb: [0x56, 0x9C, 0xD6],
                italic: false,
            },
            Self::Constant => TokenStyle {
                rgb: [0x4F, 0xC1, 0xFF],
                italic: false,
            },
            Self::Property | Self::Parameter => TokenStyle {
                rgb: [0x9C, 0xDC, 0xFE],
                italic: false,
            },
            Self::Operator => TokenStyle {
                rgb: [0xD4, 0xD4, 0xD4],
                italic: false,
            },
            Self::Punctuation => TokenStyle {
                rgb: [0x9D, 0xA5, 0xB4],
                italic: false,
            },
        }
    }
}
