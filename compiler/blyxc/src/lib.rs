#[cfg(not(target_arch = "wasm32"))]
pub mod debug_adapter;
#[cfg(not(target_arch = "wasm32"))]
pub mod debug_location;
mod diagnostic_hints;
#[cfg(not(target_arch = "wasm32"))]
pub mod diagnostics;
#[cfg(not(target_arch = "wasm32"))]
mod ffi;
#[cfg(not(target_arch = "wasm32"))]
mod host_clock;
#[cfg(not(target_arch = "wasm32"))]
pub mod language_server;
#[cfg(not(target_arch = "wasm32"))]
pub mod modules;
#[cfg(not(target_arch = "wasm32"))]
mod protocol;
mod std_data;
#[doc(hidden)]
pub mod std_primitives;
mod vector_math;
pub mod vm;
#[cfg(target_arch = "wasm32")]
mod wasm;

pub use vm::{CompiledProgram, DEFAULT_MAX_STEPS, Value, Vm};

use std::io::Write;

/// Public version label of this compiler build. Official nightly binaries carry their date.
pub const COMPILER_VERSION: &str = match option_env!("BLYX_CHANNEL_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};

pub fn execute(file: &blyx_ast::BlyxFile, steps: u64, output: impl Write) -> Result<(), String> {
    let program = CompiledProgram::compile(file);
    let mut vm = Vm::new(&program, steps, output);
    vm.run_main().map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use blyx_parser::BlyxParser;

    fn run(source: &str) -> Result<Value, String> {
        let mut parser = BlyxParser::new(source);
        let file = parser.parse_file("test.blyx");
        assert!(!parser.has_errors(), "{:?}", parser.errors());
        let program = CompiledProgram::compile(&file);
        let mut vm = Vm::new(&program, DEFAULT_MAX_STEPS, std::io::sink());
        vm.run_main()
    }

    #[test]
    fn executes_bindings_and_recursive_functions() {
        assert_eq!(
            run("fn fib(n: i64) { if n < 2 { return n; } return fib(n - 1) + fib(n - 2); } fn main() { let answer = fib(10); return answer; }")
                .unwrap(),
            Value::Int(55)
        );
    }

    #[test]
    fn short_circuits_boolean_expressions() {
        assert_eq!(run("fn main() { return false && (1 / 0 == 0); }").unwrap(), Value::Bool(false));
        assert_eq!(run("fn main() { return true || missing(); }").unwrap(), Value::Bool(true));
        assert!(run("fn main() { return true && 1; }").is_err());
    }

    #[test]
    fn arithmetic_errors_do_not_panic() {
        for expression in [
            "1 / 0",
            "1 % 0",
            "9223372036854775807 + 1",
            "9223372036854775807 * 2",
            "(-9223372036854775807 - 1) / -1",
            "-(-9223372036854775807 - 1)",
        ] {
            assert!(run(&format!("fn main() {{ return {expression}; }}")).is_err(), "{expression}");
        }
    }

    #[test]
    fn block_bindings_do_not_leak() {
        assert_eq!(
            run("fn main() { let x = 7; if true { let x = 9; } return x; }").unwrap(),
            Value::Int(7)
        );
        assert!(run("fn main() { if true { let hidden = 9; } return hidden; }").is_err());
    }

    #[test]
    fn nested_returns_escape_expressions() {
        for source in [
            "fn main() { let x = { return 42; }; return 0; }",
            "fn main() { return 1 + { return 42; }; }",
            "fn identity(x: i64) { return x; } fn main() { identity({ return 42; }); return 0; }",
        ] {
            assert_eq!(run(source).unwrap(), Value::Int(42));
        }
    }

    #[test]
    fn print_macros_evaluate_expressions() {
        assert_eq!(
            run("fn main() { println!(\"Hello, Blyx!\"); println!(1 + 2); print!(true); println!(); }")
                .unwrap(),
            Value::Unit
        );
        assert!(run("fn main() { println!(missing); }").is_err());
        assert!(run("fn main() { println!(1, 2); }").is_err());
    }
}

#[cfg(test)]
mod control_flow_tests {
    use super::*;
    use blyx_parser::BlyxParser;

    fn execute_with_budget(source: &str, budget: u64) -> Result<Value, String> {
        let mut parser = BlyxParser::new(source);
        let file = parser.parse_file("control-flow.blyx");
        assert!(!parser.has_errors(), "{:?}", parser.errors());
        let program = CompiledProgram::compile(&file);
        let mut vm = Vm::new(&program, budget, std::io::sink());
        vm.run_main()
    }

    fn run(source: &str) -> Result<Value, String> {
        execute_with_budget(source, DEFAULT_MAX_STEPS)
    }

    #[test]
    fn while_updates_outer_bindings() {
        assert_eq!(
            run("fn main() { let mut n = 0; let mut sum = 0; while n < 10 { n += 1; sum += n; } sum }")
                .unwrap(),
            Value::Int(55)
        );
    }

    #[test]
    fn assignment_precedence_and_compound_operations() {
        assert_eq!(
            run("fn main() { let mut n = 0; n = 2 + 3 * 4; n -= 2; n *= 3; n /= 4; n %= 5; n }")
                .unwrap(),
            Value::Int(4)
        );
        assert_eq!(
            run("fn main() { let mut n = 2; n += { n = 10; 3 }; n }").unwrap(),
            Value::Int(5)
        );
    }

    #[test]
    fn mutation_respects_shadowing_and_block_lifetime() {
        assert_eq!(
            run("fn main() { let mut x = 1; { x = 2; let mut x = 8; x += 1; } x }").unwrap(),
            Value::Int(2)
        );
        assert!(
            run("fn main() { let mut x = 1; { let x = 2; x = 3; } }")
                .unwrap_err()
                .contains("immutable")
        );
        assert!(
            run("fn main() { loop { let local = 1; break; } local }")
                .unwrap_err()
                .contains("unknown variable")
        );
    }

    #[test]
    fn invalid_assignments_are_errors() {
        for (source, message) in [
            ("fn main() { let x = 1; x = 2; }", "immutable"),
            ("fn main() { x = 2; }", "unknown variable"),
            ("fn main() { let mut x = 1; x = true; }", "value type"),
            ("fn main() { let mut x: i64; x = 1; }", "initializer"),
            ("fn main() { let mut x = 1; x /= 0; }", "division by zero"),
            ("fn main() { let mut x = 9223372036854775807; x += 1; }", "overflow"),
        ] {
            assert!(run(source).unwrap_err().contains(message), "{source}");
        }
    }

    #[test]
    fn continue_and_break_target_innermost_loop() {
        assert_eq!(
            run("fn main() { let mut i = 0; let mut sum = 0; while i < 10 { i += 1; if i % 2 == 0 { continue; } if i > 7 { break; } sum += i; } sum }")
                .unwrap(),
            Value::Int(16)
        );
        assert_eq!(
            run("fn main() { let mut i = 0; let mut count = 0; while i < 3 { i += 1; loop { count += 1; break; } } count }")
                .unwrap(),
            Value::Int(3)
        );
    }

    #[test]
    fn loop_returns_break_value_and_while_returns_unit() {
        assert_eq!(
            run("fn main() { let answer = loop { break 42; }; answer }").unwrap(),
            Value::Int(42)
        );
        assert_eq!(run("fn main() { while false { missing(); } }").unwrap(), Value::Unit);
        assert!(
            run("fn main() { while true { break 1; } }")
                .unwrap_err()
                .contains("only supported in loop")
        );
        assert!(run("fn main() { while 1 {} }").unwrap_err().contains("boolean"));
    }

    #[test]
    fn control_flow_propagates_through_nested_expressions() {
        assert_eq!(run("fn main() { loop { let x = { break 42; }; } }").unwrap(), Value::Int(42));
        assert_eq!(run("fn main() { loop { while true { return 7; } } }").unwrap(), Value::Int(7));
        assert_eq!(
            run("fn main() { let mut i = 0; loop { i += 1; if i < 3 { let x = { continue; }; } break i; } }")
                .unwrap(),
            Value::Int(3)
        );
        assert_eq!(
            run("fn main() { let x = loop { let unused = 3 + { break 8; }; }; x }").unwrap(),
            Value::Int(8)
        );
    }

    #[test]
    fn loop_control_cannot_escape_a_function() {
        for source in [
            "fn main() { break; }",
            "fn main() { continue; }",
            "fn helper() { break; } fn main() { loop { helper(); } }",
            "fn helper() { continue; } fn main() { loop { helper(); } }",
        ] {
            assert!(run(source).unwrap_err().contains("outside a loop"));
        }
    }

    #[test]
    fn semicolons_discard_values_but_not_control_flow() {
        assert_eq!(run("fn main() { 42 }").unwrap(), Value::Int(42));
        assert_eq!(run("fn main() { 42; }").unwrap(), Value::Unit);
        assert_eq!(run("fn main() { { return 42; }; }").unwrap(), Value::Int(42));
        assert_eq!(run("fn main() { let mut x = 0; x = 42 }").unwrap(), Value::Unit);
    }

    #[test]
    fn execution_budget_stops_empty_and_nonempty_infinite_loops() {
        for source in [
            "fn main() { loop {} }",
            "fn main() { while true { continue; } }",
            "fn main() { while { continue; } {} }",
        ] {
            assert!(execute_with_budget(source, 50).unwrap_err().contains("step limit"));
        }
    }

    #[test]
    fn recursion_is_bounded_and_counters_are_restored() {
        assert!(
            run("fn recurse() { recurse() } fn main() { recurse() }")
                .unwrap_err()
                .contains("call depth")
        );
        let mut parser = BlyxParser::new("fn main() { loop { let local = 1; missing(); } }");
        let file = parser.parse_file("test.blyx");
        let program = CompiledProgram::compile(&file);
        let mut vm = Vm::new(&program, DEFAULT_MAX_STEPS, std::io::sink());
        assert!(vm.run_main().is_err());
        assert_eq!(vm.active_depth(), 0);
        assert_eq!(vm.stack_len(), 0);
    }

    #[test]
    fn cosine_similarity_handles_scale_cancellation_and_invalid_inputs() {
        use super::vector_math::scaled_cosine;
        let subnormal = f64::from_bits(1);
        assert_eq!(scaled_cosine(&[subnormal], &[-f64::MAX]), Ok(-1.0));
        assert_eq!(scaled_cosine(&[f64::MAX, 0.0], &[0.0, subnormal]), Ok(0.0));
        let score = scaled_cosine(&[1.0, 1e-16, 1.0], &[1.0, 1.0, -1.0]).unwrap();
        assert!((score - 1e-16 / 6.0_f64.sqrt()).abs() < 1e-30);
        for source in ["cosine_similarity([], [])", "cosine_similarity([0], [1])"] {
            assert!(run(&format!("fn main() {{ {source} }}")).unwrap_err().contains("zero vector"));
        }
        assert!(scaled_cosine(&[1.0], &[]).unwrap_err().contains("equal length"));
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(scaled_cosine(&[bad], &[1.0]).unwrap_err().contains("finite"));
        }
    }

    #[test]
    fn squared_distance_handles_empty_and_signed_inputs() {
        assert_eq!(run("fn main() { squared_distance([], []) }").unwrap(), Value::Float(0.0));
        assert_eq!(
            run("fn main() { squared_distance([-1, 2], [2, -2]) }").unwrap(),
            Value::Float(25.0)
        );
        assert!(
            run("fn main() { squared_distance([0], []) }").unwrap_err().contains("equal length")
        );
        assert!(
            run("fn main() { squared_distance(1, 2) }").unwrap_err().contains("invalid arguments")
        );
    }

    #[test]
    fn signed_integer_boundaries_are_checked() {
        assert_eq!(run("fn main() { -9223372036854775808 }").unwrap(), Value::Int(i64::MIN));
        assert!(run("fn main() { 9223372036854775808 }").unwrap_err().contains("i64 range"));
        assert!(run("fn main() { -9223372036854775808 / -1 }").unwrap_err().contains("overflow"));
    }

    #[test]
    fn for_ranges_match_and_bitwise_ops_work() {
        assert_eq!(
            run("fn main() { let mut s = 0; for i in 0..5 { s += i; } for j in 1..=3 { s += j; } s }")
                .unwrap(),
            Value::Int(16)
        );
        assert_eq!(
            run("fn main() { let mut c = 0; for m in 9223372036854775806..=9223372036854775807 { c += 1; } c }")
                .unwrap(),
            Value::Int(2)
        );
        assert_eq!(
            run("fn main() { match -2 { -2 => 100, 0 => 1, _ => 0 } }").unwrap(),
            Value::Int(100)
        );
        assert_eq!(
            run("fn main() { ((0b1010 & 0b1100) | 0b0011) ^ (1 << 2) }").unwrap(),
            Value::Int(15)
        );
        assert!(run("fn main() { 1 << 64 }").is_err());
        assert!(run("fn main() { 1 >> -1 }").is_err());
    }

    #[test]
    fn simd_vector_extensions_and_realtime_clock_work() {
        let cos = run("fn main() { cosine_similarity([1.0, 0.0], [1.0, 0.0]) }").unwrap();
        assert_eq!(cos, Value::Float(1.0));
        let norm = run("fn main() { vec_norm([3.0, 4.0]) }").unwrap();
        assert_eq!(norm, Value::Float(5.0));
        let added = run("fn main() { sum(vec_add([1.0, 2.0], [3.0, 4.0])) }").unwrap();
        assert_eq!(added, Value::Float(10.0));
        let scaled = run("fn main() { sum(vec_scale([1.0, 2.0, 3.0], 2.0)) }").unwrap();
        assert_eq!(scaled, Value::Float(12.0));
        let t1 = run("fn main() { let a = clock_ns(); let b = clock_ns(); b >= a }").unwrap();
        assert_eq!(t1, Value::Bool(true));
    }
}
