#![doc = include_str!("../README.md")]

pub mod error;
pub mod parser;

pub use error::{ParseError, ParseResult};
pub use parser::parse_woql_dsl;
