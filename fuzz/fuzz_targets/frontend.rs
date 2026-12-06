#![no_main]

use blyx_lexer::{BlyxLexer, TokenKind};
use blyx_parser::BlyxParser;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|source: &str| {
    if source.len() > 512 {
        return;
    }
    let tokens = BlyxLexer::new(source).tokenize();
    let last = tokens.last().expect("lexer must emit an EOF token");
    assert!(matches!(last.kind, TokenKind::Eof));
    assert_eq!((last.span.start, last.span.end), (source.len(), source.len()));
    for token in &tokens {
        assert!(source.get(token.span.start..token.span.end).is_some());
    }
    assert!(tokens.windows(2).all(|pair| pair[0].span.end <= pair[1].span.start));
    let mut parser = BlyxParser::with_tokens(tokens);
    let _ = parser.parse_file("input.blyx");
    for error in parser.errors() {
        assert!(source.get(error.span.start..error.span.end).is_some());
    }
});
