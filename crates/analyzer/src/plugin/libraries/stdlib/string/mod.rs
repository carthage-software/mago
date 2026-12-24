//! PHP string function providers.

mod change_case;
mod escape;
mod implode;
mod length;
mod literal;
mod sprintf;
mod str_contains;
mod strlen;
mod strval;

pub use change_case::ChangeCaseProvider;
pub use escape::HtmlEscapeProvider;
pub use implode::ImplodeProvider;
pub use length::MAXIMUM_STRING_LENGTH;
pub use length::StringLengthProvider;
pub use length::StringPositionProvider;
pub use literal::LiteralCallProvider;
pub use sprintf::SprintfProvider;
pub use sprintf::resolve_sprintf;
pub use str_contains::StrContainsProvider;
pub use strlen::StrlenProvider;
pub use strval::StrvalProvider;
