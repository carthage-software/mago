#![allow(clippy::expect_used)]

mod runner {
    use std::borrow::Cow;

    use mago_allocator::LocalArena;

    use mago_database::file::File;

    use mago_syntax::cst::*;
    use mago_syntax::parser::parse_file;

    pub fn smoke_test(name: &'static str, code: &'static str) {
        let arena = LocalArena::new();
        let file = File::ephemeral(Cow::Borrowed(name.as_bytes()), Cow::Borrowed(code.as_bytes()));
        let program = parse_file(&arena, &file);
        if !program.errors.is_empty() {
            panic!("Test case '{name}' failed to parse. Errors: {:?}", program.errors);
        }
    }

    pub fn parse_error_test(name: &'static str, code: &'static str) {
        let arena = LocalArena::new();
        let file = File::ephemeral(Cow::Borrowed(name.as_bytes()), Cow::Borrowed(code.as_bytes()));
        let program = parse_file(&arena, &file);
        if program.errors.is_empty() {
            panic!("Test case '{name}' parsed without errors, but a parse error was expected.");
        }
    }

    pub fn run_expression_test(name: &'static str, expression: &'static str, expected: &'static str) {
        fn bytes_to_string(b: &[u8]) -> String {
            String::from_utf8_lossy(b).into_owned()
        }

        fn format_variable(var: &Variable<'_>) -> String {
            match var {
                Variable::Direct(direct_variable) => bytes_to_string(direct_variable.name),
                Variable::Indirect(indirect_variable) => {
                    format!("${{{}}}", format_expression(indirect_variable.expression))
                }
                Variable::Nested(nested_variable) => {
                    format!("${}", format_variable(nested_variable.variable))
                }
            }
        }

        fn format_member_selector(selector: &ClassLikeMemberSelector) -> String {
            match selector {
                ClassLikeMemberSelector::Identifier(identifier) => bytes_to_string(identifier.value),
                ClassLikeMemberSelector::Variable(variable) => format_variable(variable),
                ClassLikeMemberSelector::Expression(s) => {
                    format!("{{{}}}", format_expression(s.expression))
                }
                ClassLikeMemberSelector::Missing(_) => "<missing>".to_string(),
            }
        }

        fn format_constant_selector(selector: &ClassLikeConstantSelector) -> String {
            match selector {
                ClassLikeConstantSelector::Identifier(local_identifier) => bytes_to_string(local_identifier.value),
                ClassLikeConstantSelector::Expression(s) => {
                    format!("{{{}}}", format_expression(s.expression))
                }
                ClassLikeConstantSelector::Missing(_) => "<missing>".to_string(),
            }
        }

        fn format_expression(expr: &Expression<'_>) -> String {
            match expr {
                Expression::Parenthesized(parenthesized) => format_expression(parenthesized.expression),
                Expression::Variable(variable) => format_variable(variable),
                Expression::Binary(binary) => {
                    format!(
                        "({} {} {})",
                        format_expression(binary.lhs),
                        bytes_to_string(binary.operator.as_bytes()),
                        format_expression(binary.rhs)
                    )
                }
                Expression::UnaryPrefix(unary_prefix) => {
                    format!(
                        "({} {})",
                        bytes_to_string(unary_prefix.operator.as_bytes()),
                        format_expression(unary_prefix.operand)
                    )
                }
                Expression::UnaryPostfix(unary_postfix) => {
                    format!("({} {})", format_expression(unary_postfix.operand), unary_postfix.operator.as_str())
                }
                Expression::Literal(literal) => match literal {
                    Literal::String(s) => bytes_to_string(s.raw),
                    Literal::Integer(i) => bytes_to_string(i.raw),
                    Literal::Float(f) => bytes_to_string(f.raw),
                    Literal::True(_) => "true".to_string(),
                    Literal::False(_) => "false".to_string(),
                    Literal::Null(_) => "null".to_string(),
                },
                Expression::Assignment(assignment) => {
                    format!(
                        "({} {} {})",
                        format_expression(assignment.lhs),
                        assignment.operator.as_str(),
                        format_expression(assignment.rhs)
                    )
                }
                Expression::Conditional(conditional) => match conditional.then {
                    Some(then) => format!(
                        "( {} ? {} : {} )",
                        format_expression(conditional.condition),
                        format_expression(then),
                        format_expression(conditional.r#else)
                    ),
                    None => format!(
                        "({} ?: {})",
                        format_expression(conditional.condition),
                        format_expression(conditional.r#else)
                    ),
                },
                Expression::ConstantAccess(ConstantAccess { name }) => bytes_to_string(name.value()),
                Expression::Identifier(identifier) => bytes_to_string(identifier.value()),
                Expression::Construct(Construct::Print(construct)) => {
                    format!("(print {})", format_expression(construct.value))
                }
                Expression::Yield(yield_expr) => match yield_expr {
                    Yield::Value(yield_value) => match yield_value.value {
                        Some(value) => format!("(yield {})", format_expression(value)),
                        None => "yield".to_string(),
                    },
                    Yield::Pair(yield_pair) => format!(
                        "(yield {} => {})",
                        format_expression(yield_pair.key),
                        format_expression(yield_pair.value)
                    ),
                    Yield::From(yield_from) => format!("(yield from {})", format_expression(yield_from.iterator)),
                },
                Expression::Instantiation(instantiation) => {
                    format!("(new {})", format_expression(instantiation.class))
                }
                Expression::Clone(clone) => {
                    format!("(clone {})", format_expression(clone.object))
                }
                Expression::Throw(throw) => {
                    format!("(throw {})", format_expression(throw.exception))
                }
                Expression::Construct(Construct::Require(require_construct)) => {
                    format!("(require {})", format_expression(require_construct.value))
                }
                Expression::Construct(Construct::RequireOnce(require_once_construct)) => {
                    format!("(require_once {})", format_expression(require_once_construct.value))
                }
                Expression::Construct(Construct::Include(include_construct)) => {
                    format!("(include {})", format_expression(include_construct.value))
                }
                Expression::Construct(Construct::IncludeOnce(include_once_construct)) => {
                    format!("(include_once {})", format_expression(include_once_construct.value))
                }
                Expression::Call(call) => match call {
                    Call::Function(function_call) => format!("({}())", format_expression(function_call.function)),
                    Call::Method(method_call) => {
                        format!(
                            "({}->{}())",
                            format_expression(method_call.object),
                            format_member_selector(&method_call.method),
                        )
                    }
                    Call::NullSafeMethod(null_safe_method_call) => {
                        format!(
                            "({}?->{}())",
                            format_expression(null_safe_method_call.object),
                            format_member_selector(&null_safe_method_call.method),
                        )
                    }
                    Call::StaticMethod(static_method_call) => {
                        format!(
                            "({}::{}())",
                            format_expression(static_method_call.class),
                            format_member_selector(&static_method_call.method),
                        )
                    }
                },
                Expression::Access(access) => match access {
                    Access::Property(property_access) => {
                        format!(
                            "({}->{})",
                            format_expression(property_access.object),
                            format_member_selector(&property_access.property),
                        )
                    }
                    Access::NullSafeProperty(null_safe_property_access) => {
                        format!(
                            "({}?->{})",
                            format_expression(null_safe_property_access.object),
                            format_member_selector(&null_safe_property_access.property),
                        )
                    }
                    Access::StaticProperty(static_property_access) => {
                        format!(
                            "({}::{})",
                            format_expression(static_property_access.class),
                            format_variable(&static_property_access.property),
                        )
                    }
                    Access::ClassConstant(class_constant_access) => {
                        format!(
                            "({}::{})",
                            format_expression(class_constant_access.class),
                            format_constant_selector(&class_constant_access.constant),
                        )
                    }
                },
                Expression::Error(_) => "<error>".to_string(),
                _ => {
                    let expression_kind = Node::Expression(expr)
                        .children()
                        .first()
                        .map_or_else(|| "<unknown>".to_string(), |t| t.kind().to_string());

                    panic!("unsupported expression kind for formatting: {expression_kind}");
                }
            }
        }

        let code = format!("<?php {expression};");
        let arena = LocalArena::new();
        let file = File::ephemeral(Cow::Borrowed(name.as_bytes()), Cow::Owned(code.into_bytes()));

        let program = parse_file(&arena, &file);
        if !program.errors.is_empty() {
            panic!("Test case '{name}' failed to parse. Errors: {:?}", program.errors);
        }

        let statement = program.statements.get(1).expect("Expected an expression statement here");
        let Statement::Expression(expression) = statement else {
            panic!("Expected an expression statement, found `{statement:#?}`");
        };

        let formatted_ast = format_expression(expression.expression);

        assert_eq!(formatted_ast, expected, "Test case '{name}' failed. Expression does not match expected output.");
    }
}

mod parser {
    macro_rules! test_expression {
        ($name:ident, $expression:expr, $expected:expr) => {
            #[test]
            fn $name() {
                crate::runner::run_expression_test(stringify!($name), $expression, $expected);
            }
        };
    }

    macro_rules! smoke_test {
        ($name:ident, $expression:expr) => {
            #[test]
            fn $name() {
                crate::runner::smoke_test(stringify!($name), $expression);
            }
        };
    }

    macro_rules! parse_error_test {
        ($name:ident, $code:expr) => {
            #[test]
            fn $name() {
                crate::runner::parse_error_test(stringify!($name), $code);
            }
        };
    }

    // Reference `&` is only valid in specific positions (assignment RHS after `=`,
    // array element value, yield value, `foreach ... as &$v`). It must be rejected
    // elsewhere, matching PHP's parser.
    parse_error_test!(reference_after_int_cast, "<?php $x = (int) &$b;");
    parse_error_test!(reference_after_string_cast, "<?php $x = (string) &$b;");
    parse_error_test!(reference_after_unary_minus, "<?php $x = -&$b;");
    parse_error_test!(reference_after_error_control, "<?php $x = @&$b;");
    parse_error_test!(reference_after_not, "<?php $x = !&$b;");
    parse_error_test!(reference_after_binary_plus, "<?php $x = $a + &$b;");
    parse_error_test!(reference_after_binary_mul, "<?php $x = $a * &$b;");
    parse_error_test!(reference_after_echo, "<?php echo &$b;");
    parse_error_test!(reference_after_print, "<?php print &$b;");
    parse_error_test!(reference_after_return, "<?php function f() { return &$b; }");
    parse_error_test!(reference_in_compound_assign_add, "<?php $a += &$b;");
    parse_error_test!(reference_in_function_call_arg, "<?php f(&$b);");
    parse_error_test!(reference_in_array_index, "<?php $x = $a[&$b];");
    parse_error_test!(reference_in_yield_pair_value_after_key, "<?php function f() { yield $k => &$v; }");

    // Positive cases — these positions ARE valid and must continue to parse.
    smoke_test!(reference_in_assignment_rhs, "<?php $a = &$b;");
    smoke_test!(reference_in_array_literal, "<?php $x = [&$b];");
    smoke_test!(reference_in_array_value_after_key, "<?php $x = ['k' => &$b];");
    smoke_test!(reference_in_foreach_value, "<?php foreach ($a as &$v) {}");
    smoke_test!(reference_in_foreach_key_value, "<?php foreach ($a as $k => &$v) {}");
    smoke_test!(reference_in_yield_value, "<?php function f() { yield &$b; }");
    smoke_test!(reference_in_list_destructuring, "<?php list(&$a) = $b;");
    smoke_test!(reference_in_short_list_destructuring, "<?php [&$a] = $b;");
    smoke_test!(reference_in_array_append, "<?php $a[] = &$b;");

    test_expression!(assign_ref_static_call, "$a = &B::c()", "($a = (& (B::c())))");
    test_expression!(assign_ref_func_call, "$a = &b()", "($a = (& (b())))");
    test_expression!(assign_ref_method_call, "$a = &$b->c()", "($a = (& ($b->c())))");
    test_expression!(assign_ref_null_method_call, "$a = &$b?->c()", "($a = (& ($b?->c())))");
    test_expression!(unary_minus_vs_mul, "$a = -$b * $c", "($a = ((- $b) * $c))");
    test_expression!(unary_minus_vs_add, "$a = -$b + $c", "($a = ((- $b) + $c))");
    test_expression!(unary_minus_vs_div, "$a = -$b / $c", "($a = ((- $b) / $c))");
    test_expression!(unary_minus_vs_sub, "$a = -$b - $c", "($a = ((- $b) - $c))");
    test_expression!(unary_minus_vs_mod, "$a = -$b % $c", "($a = ((- $b) % $c))");
    test_expression!(unary_minus_vs_pow, "$a = -$b ** $c", "($a = (- ($b ** $c)))");
    test_expression!(unary_minus_vs_shift_left, "$a = -$b << $c", "($a = ((- $b) << $c))");
    test_expression!(unary_minus_vs_shift_right, "$a = -$b >> $c", "($a = ((- $b) >> $c))");
    test_expression!(unary_minus_vs_bitwise_and, "$a = -$b & $c", "($a = ((- $b) & $c))");
    test_expression!(unary_minus_vs_bitwise_or, "$a = -$b | $c", "($a = ((- $b) | $c))");
    test_expression!(unary_minus_vs_bitwise_xor, "$a = -$b ^ $c", "($a = ((- $b) ^ $c))");
    test_expression!(unary_minus_vs_less_than, "$a = -$b < $c", "($a = ((- $b) < $c))");
    test_expression!(unary_minus_vs_less_than_equal, "$a = -$b <= $c", "($a = ((- $b) <= $c))");
    test_expression!(unary_minus_vs_greater_than, "$a = -$b > $c", "($a = ((- $b) > $c))");
    test_expression!(unary_minus_vs_greater_than_equal, "$a = -$b >= $c", "($a = ((- $b) >= $c))");
    test_expression!(unary_minus_vs_equal, "$a = -$b == $c", "($a = ((- $b) == $c))");
    test_expression!(unary_minus_vs_identical, "$a = -$b === $c", "($a = ((- $b) === $c))");
    test_expression!(unary_minus_vs_not_equal, "$a = -$b != $c", "($a = ((- $b) != $c))");
    test_expression!(unary_minus_vs_not_identical, "$a = -$b !== $c", "($a = ((- $b) !== $c))");
    test_expression!(unary_minus_vs_spaceship, "$a = -$b <=> $c", "($a = ((- $b) <=> $c))");
    test_expression!(unary_minus_vs_coalesce, "$a = -$b ?? $c", "($a = ((- $b) ?? $c))");
    test_expression!(unary_minus_vs_logical_and_word, "$a = -$b and $c", "(($a = (- $b)) and $c)");
    test_expression!(unary_minus_vs_logical_or_word, "$a = -$b or $c", "(($a = (- $b)) or $c)");
    test_expression!(unary_minus_vs_logical_xor_word, "$a = -$b xor $c", "(($a = (- $b)) xor $c)");
    test_expression!(unary_minus_vs_logical_and_op, "$a = -$b && $c", "($a = ((- $b) && $c))");
    test_expression!(unary_minus_vs_logical_or_op, "$a = -$b || $c", "($a = ((- $b) || $c))");
    test_expression!(unary_minus_vs_ternary, "$a = -$b ? $c : $d", "($a = ( (- $b) ? $c : $d ))");
    test_expression!(error_control_vs_mul, "$a = @$b * $c", "($a = ((@ $b) * $c))");
    test_expression!(error_control_vs_add, "$a = @$b + $c", "($a = ((@ $b) + $c))");
    test_expression!(error_control_vs_div, "$a = @$b / $c", "($a = ((@ $b) / $c))");
    test_expression!(error_control_vs_sub, "$a = @$b - $c", "($a = ((@ $b) - $c))");
    test_expression!(error_control_vs_mod, "$a = @$b % $c", "($a = ((@ $b) % $c))");
    test_expression!(error_control_vs_pow, "$a = @$b ** $c", "($a = (@ ($b ** $c)))");
    test_expression!(error_control_vs_shift_left, "$a = @$b << $c", "($a = ((@ $b) << $c))");
    test_expression!(error_control_vs_shift_right, "$a = @$b >> $c", "($a = ((@ $b) >> $c))");
    test_expression!(error_control_vs_bitwise_and, "$a = @$b & $c", "($a = ((@ $b) & $c))");
    test_expression!(error_control_vs_bitwise_or, "$a = @$b | $c", "($a = ((@ $b) | $c))");
    test_expression!(error_control_vs_bitwise_xor, "$a = @$b ^ $c", "($a = ((@ $b) ^ $c))");
    test_expression!(error_control_vs_less_than, "$a = @$b < $c", "($a = ((@ $b) < $c))");
    test_expression!(error_control_vs_less_than_equal, "$a = @$b <= $c", "($a = ((@ $b) <= $c))");
    test_expression!(error_control_vs_greater_than, "$a = @$b > $c", "($a = ((@ $b) > $c))");
    test_expression!(error_control_vs_greater_than_equal, "$a = @$b >= $c", "($a = ((@ $b) >= $c))");
    test_expression!(error_control_vs_equal, "$a = @$b == $c", "($a = ((@ $b) == $c))");
    test_expression!(error_control_vs_identical, "$a = @$b === $c", "($a = ((@ $b) === $c))");
    test_expression!(error_control_vs_not_equal, "$a = @$b != $c", "($a = ((@ $b) != $c))");
    test_expression!(error_control_vs_not_identical, "$a = @$b !== $c", "($a = ((@ $b) !== $c))");
    test_expression!(error_control_vs_spaceship, "$a = @$b <=> $c", "($a = ((@ $b) <=> $c))");
    test_expression!(error_control_vs_coalesce, "$a = @$b ?? $c", "($a = ((@ $b) ?? $c))");
    test_expression!(error_control_vs_logical_and_word, "$a = @$b and $c", "(($a = (@ $b)) and $c)");
    test_expression!(error_control_vs_logical_or_word, "$a = @$b or $c", "(($a = (@ $b)) or $c)");
    test_expression!(error_control_vs_logical_xor_word, "$a = @$b xor $c", "(($a = (@ $b)) xor $c)");
    test_expression!(error_control_vs_logical_and_op, "$a = @$b && $c", "($a = ((@ $b) && $c))");
    test_expression!(error_control_vs_logical_or_op, "$a = @$b || $c", "($a = ((@ $b) || $c))");
    test_expression!(error_control_vs_ternary, "$a = @$b ? $c : $d", "($a = ( (@ $b) ? $c : $d ))");
    test_expression!(by_ref_vs_mul, "$a = &$b * $c", "(($a = (& $b)) * $c)");
    test_expression!(by_ref_vs_add, "$a = &$b + $c", "(($a = (& $b)) + $c)");
    test_expression!(by_ref_vs_div, "$a = &$b / $c", "(($a = (& $b)) / $c)");
    test_expression!(by_ref_vs_sub, "$a = &$b - $c", "(($a = (& $b)) - $c)");
    test_expression!(by_ref_vs_mod, "$a = &$b % $c", "(($a = (& $b)) % $c)");
    test_expression!(by_ref_vs_pow, "$a = &$b ** $c", "(($a = (& $b)) ** $c)");
    test_expression!(by_ref_vs_shift_left, "$a = &$b << $c", "(($a = (& $b)) << $c)");
    test_expression!(by_ref_vs_shift_right, "$a = &$b >> $c", "(($a = (& $b)) >> $c)");
    test_expression!(by_ref_vs_bitwise_and, "$a = &$b & $c", "(($a = (& $b)) & $c)");
    test_expression!(by_ref_vs_bitwise_or, "$a = &$b | $c", "(($a = (& $b)) | $c)");
    test_expression!(by_ref_vs_bitwise_xor, "$a = &$b ^ $c", "(($a = (& $b)) ^ $c)");
    test_expression!(by_ref_vs_less_than, "$a = &$b < $c", "(($a = (& $b)) < $c)");
    test_expression!(by_ref_vs_less_than_equal, "$a = &$b <= $c", "(($a = (& $b)) <= $c)");
    test_expression!(by_ref_vs_greater_than, "$a = &$b > $c", "(($a = (& $b)) > $c)");
    test_expression!(by_ref_vs_greater_than_equal, "$a = &$b >= $c", "(($a = (& $b)) >= $c)");
    test_expression!(by_ref_vs_equal, "$a = &$b == $c", "(($a = (& $b)) == $c)");
    test_expression!(by_ref_vs_identical, "$a = &$b === $c", "(($a = (& $b)) === $c)");
    test_expression!(by_ref_vs_not_equal, "$a = &$b != $c", "(($a = (& $b)) != $c)");
    test_expression!(by_ref_vs_not_identical, "$a = &$b !== $c", "(($a = (& $b)) !== $c)");
    test_expression!(by_ref_vs_spaceship, "$a = &$b <=> $c", "(($a = (& $b)) <=> $c)");
    test_expression!(by_ref_vs_coalesce, "$a = &$b ?? $c", "(($a = (& $b)) ?? $c)");
    test_expression!(by_ref_vs_logical_and_word, "$a = &$b and $c", "(($a = (& $b)) and $c)");
    test_expression!(by_ref_vs_logical_or_word, "$a = &$b or $c", "(($a = (& $b)) or $c)");
    test_expression!(by_ref_vs_logical_xor_word, "$a = &$b xor $c", "(($a = (& $b)) xor $c)");
    test_expression!(by_ref_vs_logical_and_op, "$a = &$b && $c", "(($a = (& $b)) && $c)");
    test_expression!(by_ref_vs_logical_or_op, "$a = &$b || $c", "(($a = (& $b)) || $c)");
    test_expression!(by_ref_vs_ternary, "$a = &$b ? $c : $d", "( ($a = (& $b)) ? $c : $d )");
    test_expression!(pre_inc_vs_mul, "$a = ++$b * $c", "($a = ((++ $b) * $c))");
    test_expression!(pre_inc_vs_add, "$a = ++$b + $c", "($a = ((++ $b) + $c))");
    test_expression!(pre_inc_vs_div, "$a = ++$b / $c", "($a = ((++ $b) / $c))");
    test_expression!(pre_inc_vs_sub, "$a = ++$b - $c", "($a = ((++ $b) - $c))");
    test_expression!(pre_inc_vs_mod, "$a = ++$b % $c", "($a = ((++ $b) % $c))");
    test_expression!(pre_inc_vs_pow, "$a = ++$b ** $c", "($a = ((++ $b) ** $c))");
    test_expression!(pre_inc_vs_shift_left, "$a = ++$b << $c", "($a = ((++ $b) << $c))");
    test_expression!(pre_inc_vs_shift_right, "$a = ++$b >> $c", "($a = ((++ $b) >> $c))");
    test_expression!(pre_inc_vs_bitwise_and, "$a = ++$b & $c", "($a = ((++ $b) & $c))");
    test_expression!(pre_inc_vs_bitwise_or, "$a = ++$b | $c", "($a = ((++ $b) | $c))");
    test_expression!(pre_inc_vs_bitwise_xor, "$a = ++$b ^ $c", "($a = ((++ $b) ^ $c))");
    test_expression!(pre_inc_vs_less_than, "$a = ++$b < $c", "($a = ((++ $b) < $c))");
    test_expression!(pre_inc_vs_less_than_equal, "$a = ++$b <= $c", "($a = ((++ $b) <= $c))");
    test_expression!(pre_inc_vs_greater_than, "$a = ++$b > $c", "($a = ((++ $b) > $c))");
    test_expression!(pre_inc_vs_greater_than_equal, "$a = ++$b >= $c", "($a = ((++ $b) >= $c))");
    test_expression!(pre_inc_vs_equal, "$a = ++$b == $c", "($a = ((++ $b) == $c))");
    test_expression!(pre_inc_vs_identical, "$a = ++$b === $c", "($a = ((++ $b) === $c))");
    test_expression!(pre_inc_vs_not_equal, "$a = ++$b != $c", "($a = ((++ $b) != $c))");
    test_expression!(pre_inc_vs_not_identical, "$a = ++$b !== $c", "($a = ((++ $b) !== $c))");
    test_expression!(pre_inc_vs_spaceship, "$a = ++$b <=> $c", "($a = ((++ $b) <=> $c))");
    test_expression!(pre_inc_vs_coalesce, "$a = ++$b ?? $c", "($a = ((++ $b) ?? $c))");
    test_expression!(pre_inc_vs_logical_and_word, "$a = ++$b and $c", "(($a = (++ $b)) and $c)");
    test_expression!(pre_inc_vs_logical_or_word, "$a = ++$b or $c", "(($a = (++ $b)) or $c)");
    test_expression!(pre_inc_vs_logical_xor_word, "$a = ++$b xor $c", "(($a = (++ $b)) xor $c)");
    test_expression!(pre_inc_vs_logical_and_op, "$a = ++$b && $c", "($a = ((++ $b) && $c))");
    test_expression!(pre_inc_vs_logical_or_op, "$a = ++$b || $c", "($a = ((++ $b) || $c))");
    test_expression!(pre_inc_vs_ternary, "$a = ++$b ? $c : $d", "($a = ( (++ $b) ? $c : $d ))");
    test_expression!(pre_dec_vs_mul, "$a = --$b * $c", "($a = ((-- $b) * $c))");
    test_expression!(pre_dec_vs_add, "$a = --$b + $c", "($a = ((-- $b) + $c))");
    test_expression!(pre_dec_vs_div, "$a = --$b / $c", "($a = ((-- $b) / $c))");
    test_expression!(pre_dec_vs_sub, "$a = --$b - $c", "($a = ((-- $b) - $c))");
    test_expression!(pre_dec_vs_mod, "$a = --$b % $c", "($a = ((-- $b) % $c))");
    test_expression!(pre_dec_vs_pow, "$a = --$b ** $c", "($a = ((-- $b) ** $c))");
    test_expression!(pre_dec_vs_shift_left, "$a = --$b << $c", "($a = ((-- $b) << $c))");
    test_expression!(pre_dec_vs_shift_right, "$a = --$b >> $c", "($a = ((-- $b) >> $c))");
    test_expression!(pre_dec_vs_bitwise_and, "$a = --$b & $c", "($a = ((-- $b) & $c))");
    test_expression!(pre_dec_vs_bitwise_or, "$a = --$b | $c", "($a = ((-- $b) | $c))");
    test_expression!(pre_dec_vs_bitwise_xor, "$a = --$b ^ $c", "($a = ((-- $b) ^ $c))");
    test_expression!(pre_dec_vs_less_than, "$a = --$b < $c", "($a = ((-- $b) < $c))");
    test_expression!(pre_dec_vs_less_than_equal, "$a = --$b <= $c", "($a = ((-- $b) <= $c))");
    test_expression!(pre_dec_vs_greater_than, "$a = --$b > $c", "($a = ((-- $b) > $c))");
    test_expression!(pre_dec_vs_greater_than_equal, "$a = --$b >= $c", "($a = ((-- $b) >= $c))");
    test_expression!(pre_dec_vs_equal, "$a = --$b == $c", "($a = ((-- $b) == $c))");
    test_expression!(pre_dec_vs_identical, "$a = --$b === $c", "($a = ((-- $b) === $c))");
    test_expression!(pre_dec_vs_not_equal, "$a = --$b != $c", "($a = ((-- $b) != $c))");
    test_expression!(pre_dec_vs_not_identical, "$a = --$b !== $c", "($a = ((-- $b) !== $c))");
    test_expression!(pre_dec_vs_spaceship, "$a = --$b <=> $c", "($a = ((-- $b) <=> $c))");
    test_expression!(pre_dec_vs_coalesce, "$a = --$b ?? $c", "($a = ((-- $b) ?? $c))");
    test_expression!(pre_dec_vs_logical_and_word, "$a = --$b and $c", "(($a = (-- $b)) and $c)");
    test_expression!(pre_dec_vs_logical_or_word, "$a = --$b or $c", "(($a = (-- $b)) or $c)");
    test_expression!(pre_dec_vs_logical_xor_word, "$a = --$b xor $c", "(($a = (-- $b)) xor $c)");
    test_expression!(pre_dec_vs_logical_and_op, "$a = --$b && $c", "($a = ((-- $b) && $c))");
    test_expression!(pre_dec_vs_logical_or_op, "$a = --$b || $c", "($a = ((-- $b) || $c))");
    test_expression!(pre_dec_vs_ternary, "$a = --$b ? $c : $d", "($a = ( (-- $b) ? $c : $d ))");
    test_expression!(not_vs_mul, "$a = !$b * $c", "($a = ((! $b) * $c))");
    test_expression!(not_vs_add, "$a = !$b + $c", "($a = ((! $b) + $c))");
    test_expression!(not_vs_div, "$a = !$b / $c", "($a = ((! $b) / $c))");
    test_expression!(not_vs_sub, "$a = !$b - $c", "($a = ((! $b) - $c))");
    test_expression!(not_vs_mod, "$a = !$b % $c", "($a = ((! $b) % $c))");
    test_expression!(not_vs_pow, "$a = !$b ** $c", "($a = (! ($b ** $c)))");
    test_expression!(not_vs_shift_left, "$a = !$b << $c", "($a = ((! $b) << $c))");
    test_expression!(not_vs_shift_right, "$a = !$b >> $c", "($a = ((! $b) >> $c))");
    test_expression!(not_vs_bitwise_and, "$a = !$b & $c", "($a = ((! $b) & $c))");
    test_expression!(not_vs_bitwise_or, "$a = !$b | $c", "($a = ((! $b) | $c))");
    test_expression!(not_vs_bitwise_xor, "$a = !$b ^ $c", "($a = ((! $b) ^ $c))");
    test_expression!(not_vs_less_than, "$a = !$b < $c", "($a = ((! $b) < $c))");
    test_expression!(not_vs_less_than_equal, "$a = !$b <= $c", "($a = ((! $b) <= $c))");
    test_expression!(not_vs_greater_than, "$a = !$b > $c", "($a = ((! $b) > $c))");
    test_expression!(not_vs_greater_than_equal, "$a = !$b >= $c", "($a = ((! $b) >= $c))");
    test_expression!(not_vs_equal, "$a = !$b == $c", "($a = ((! $b) == $c))");
    test_expression!(not_vs_identical, "$a = !$b === $c", "($a = ((! $b) === $c))");
    test_expression!(not_vs_not_equal, "$a = !$b != $c", "($a = ((! $b) != $c))");
    test_expression!(not_vs_not_identical, "$a = !$b !== $c", "($a = ((! $b) !== $c))");
    test_expression!(not_vs_spaceship, "$a = !$b <=> $c", "($a = ((! $b) <=> $c))");
    test_expression!(not_vs_coalesce, "$a = !$b ?? $c", "($a = ((! $b) ?? $c))");
    test_expression!(not_vs_logical_and_word, "$a = !$b and $c", "(($a = (! $b)) and $c)");
    test_expression!(not_vs_logical_or_word, "$a = !$b or $c", "(($a = (! $b)) or $c)");
    test_expression!(not_vs_logical_xor_word, "$a = !$b xor $c", "(($a = (! $b)) xor $c)");
    test_expression!(not_vs_logical_and_op, "$a = !$b && $c", "($a = ((! $b) && $c))");
    test_expression!(not_vs_logical_or_op, "$a = !$b || $c", "($a = ((! $b) || $c))");
    test_expression!(not_vs_ternary, "$a = !$b ? $c : $d", "($a = ( (! $b) ? $c : $d ))");
    test_expression!(include_equal, "$a = include $b == $c", "($a = (include ($b == $c)))");
    test_expression!(include_once_equal, "$a = include_once $b == $c", "($a = (include_once ($b == $c)))");
    test_expression!(require_equal, "$a = require $b == $c", "($a = (require ($b == $c)))");
    test_expression!(require_once_equal, "$a = require_once $b == $c", "($a = (require_once ($b == $c)))");
    test_expression!(error_control_include_equal, "$a = @include $b == $c", "($a = (@ (include ($b == $c))))");
    test_expression!(
        error_control_include_once_equal,
        "$a = @include_once $b == $c",
        "($a = (@ (include_once ($b == $c))))"
    );
    test_expression!(error_control_require_equal, "$a = @require $b == $c", "($a = (@ (require ($b == $c))))");
    test_expression!(
        error_control_require_once_equal,
        "$a = @require_once $b == $c",
        "($a = (@ (require_once ($b == $c))))"
    );
    test_expression!(paren_error_control_include_equal, "$a = (@include $b) == $c", "($a = ((@ (include $b)) == $c))");
    test_expression!(
        paren_error_control_include_once_equal,
        "$a = (@include_once $b) == $c",
        "($a = ((@ (include_once $b)) == $c))"
    );
    test_expression!(paren_error_control_require_equal, "$a = (@require $b) == $c", "($a = ((@ (require $b)) == $c))");
    test_expression!(
        paren_error_control_require_once_equal,
        "$a = (@require_once $b) == $c",
        "($a = ((@ (require_once $b)) == $c))"
    );
    test_expression!(paren_new_equal, "$a = (new C) == $b", "($a = ((new C) == $b))");
    test_expression!(no_paren_new_equal, "$a = new C == $b", "($a = ((new C) == $b))");
    test_expression!(paren_error_control_new_equal, "$a = @(new C) == $b", "($a = ((@ (new C)) == $b))");
    test_expression!(no_paren_error_control_new_equal, "$a = @new C == $b", "($a = ((@ (new C)) == $b))");
    test_expression!(
        complex_arithmetic_and_logic,
        "$a = ++$b * -$c + $d / $e ** $f && $g || $h",
        "($a = (((((++ $b) * (- $c)) + ($d / ($e ** $f))) && $g) || $h))"
    );
    test_expression!(
        complex_ternary_and_coalesce,
        "$a = $b ?? $c ? $d + $e : $f - $g",
        "($a = ( ($b ?? $c) ? ($d + $e) : ($f - $g) ))"
    );
    test_expression!(complex_assignments_and_pow, "$a = $b += $c ** $d ** $e", "($a = ($b += ($c ** ($d ** $e))))");
    test_expression!(
        complex_error_control_and_instanceof,
        "$a = @$b instanceof C + $d",
        "($a = (((@ $b) instanceof C) + $d))"
    );
    test_expression!(
        complex_logical_words_and_ops,
        "$a = $b and $c || $d xor $e && $f",
        "((($a = $b) and ($c || $d)) xor ($e && $f))"
    );
    test_expression!(
        complex_shifts_and_arithmetic,
        "$a = $b << $c + $d * $e >> $f - $g",
        "($a = (($b << ($c + ($d * $e))) >> ($f - $g)))"
    );
    test_expression!(
        complex_unary_and_binary_mix,
        "$a = !$b + ~$c * --$d / @$e",
        "($a = ((! $b) + (((~ $c) * (-- $d)) / (@ $e))))"
    );
    test_expression!(
        complex_nested_ternary,
        "$a = $b ? $c ? $d : $e : $f ? $g : $h",
        "($a = ( ( $b ? ( $c ? $d : $e ) : $f ) ? $g : $h ))"
    );
    test_expression!(
        complex_coalesce_and_ternary,
        "$a = $b ?? $c ? $d : $e ?? $f",
        "($a = ( ($b ?? $c) ? $d : ($e ?? $f) ))"
    );
    test_expression!(
        complex_arithmetic_and_spaceship,
        "$a = $b + $c * $d <=> $e / $f - $g",
        "($a = (($b + ($c * $d)) <=> (($e / $f) - $g)))"
    );
    test_expression!(
        complex_all_logical,
        "$a = $b && $c || $d and $e xor $f or $g",
        "(((($a = (($b && $c) || $d)) and $e) xor $f) or $g)"
    );
    test_expression!(complex_pre_inc_and_pow, "$a = ++$b ** $c * $d", "($a = (((++ $b) ** $c) * $d))");
    test_expression!(complex_by_ref_and_coalesce, "$a = &$b ?? $c + $d", "(($a = (& $b)) ?? ($c + $d))");
    test_expression!(complex_minus_pow_mul_add, "$a = -$b ** $c * $d + $e", "($a = (((- ($b ** $c)) * $d) + $e))");
    test_expression!(
        complex_div_mul_mod_add_sub,
        "$a = $b / $c * $d % $e + $f - $g",
        "($a = ((((($b / $c) * $d) % $e) + $f) - $g))"
    );
    test_expression!(
        complex_ternary_with_assignments,
        "$a = $b ? $c = $d : $e = $f",
        "($a = ( $b ? ($c = $d) : ($e = $f) ))"
    );
    test_expression!(
        complex_instanceof_and_logical,
        "$a = $b instanceof C && $d instanceof E",
        "($a = (($b instanceof C) && ($d instanceof E)))"
    );
    test_expression!(complex_not_and_instanceof, "$a = !$b instanceof C", "($a = (! ($b instanceof C)))");
    test_expression!(
        complex_cast_and_instanceof,
        "(object) 1 instanceof stdClass",
        "(((object) 1) instanceof stdClass)"
    );
    test_expression!(complex_bitwise_not_and_instanceof, "~$a instanceof C", "((~ $a) instanceof C)");
    test_expression!(complex_unary_minus_and_instanceof, "-$a instanceof C", "((- $a) instanceof C)");
    test_expression!(instanceof_before_pow, "$a instanceof B ** $c", "(($a instanceof B) ** $c)");
    test_expression!(instanceof_chain, "$a instanceof B instanceof $c", "(($a instanceof B) instanceof $c)");
    test_expression!(instanceof_dynamic_class_before_pow, "$a instanceof $b->c ** 2", "(($a instanceof ($b->c)) ** 2)");
    test_expression!(complex_clone_and_arrow, "$a = clone $b * $c", "($a = ((clone $b) * $c))");
    test_expression!(complex_clone_and_assignment, "clone $b = 1", "(clone ($b = 1))");
    test_expression!(complex_error_control_on_ternary, "$a = @$b ? $c : $d - $e", "($a = ( (@ $b) ? $c : ($d - $e) ))");
    test_expression!(
        complex_long_arithmetic_chain,
        "$a = $b + $c - $d * $e / $f % $g ** $h",
        "($a = (($b + $c) - ((($d * $e) / $f) % ($g ** $h))))"
    );
    test_expression!(
        complex_right_assoc_chain,
        "$a = $b ?? $c ?? $d ? $e : $f",
        "($a = ( ($b ?? ($c ?? $d)) ? $e : $f ))"
    );
    test_expression!(complex_left_assoc_chain, "$a = $b - $c + $d - $e", "($a = ((($b - $c) + $d) - $e))");
    test_expression!(
        complex_mixed_assoc_chain,
        "$a = $b ** $c + $d - $e ** $f",
        "($a = ((($b ** $c) + $d) - ($e ** $f)))"
    );
    test_expression!(complex_unary_on_right_of_binary, "$a = $b * ++$c - ~$d", "($a = (($b * (++ $c)) - (~ $d)))");
    test_expression!(
        complex_low_precedence_words_interleaved,
        "$a = $b == $c and $d != $e or $f > $g xor $h < $i",
        "((($a = ($b == $c)) and ($d != $e)) or (($f > $g) xor ($h < $i)))"
    );
    test_expression!(
        complex_bitwise_interleaved_with_arithmetic,
        "$a = $b + $c & $d * $e | $f ^ $g - $h",
        "($a = ((($b + $c) & ($d * $e)) | ($f ^ ($g - $h))))"
    );
    test_expression!(complex_ternary_in_coalesce, "$a = $b ?? $c ? $d : $e", "($a = ( ($b ?? $c) ? $d : $e ))");
    test_expression!(complex_coalesce_in_coalesce, "$a = $b ?? $c ?? $d", "($a = ($b ?? ($c ?? $d)))");
    test_expression!(complex_assignment_in_condition, "$a = ($b = $c) ? $d : $e", "($a = ( ($b = $c) ? $d : $e ))");
    test_expression!(complex_multiple_unary, "$a = !-++$b", "($a = (! (- (++ $b))))");
    test_expression!(complex_identical_vs_coalesce, "$a = $b === $c ?? $d", "($a = (($b === $c) ?? $d))");
    test_expression!(complex_coalesce_vs_identical, "$a = $b ?? $c === $d", "($a = ($b ?? ($c === $d)))");
    test_expression!(complex_pow_is_right_associative, "$a = $b ** $c ** $d", "($a = ($b ** ($c ** $d)))");
    test_expression!(complex_concat_is_left_associative, "$a = $b . $c . $d", "($a = (($b . $c) . $d))");
    test_expression!(complex_error_control_and_pre_inc, "$a = @++$b ** $c", "($a = (@ ((++ $b) ** $c)))");
    test_expression!(
        complex_long_chain_with_parens,
        "$a = ($b + $c) * ($d - $e) / (($f % $g) ** $h)",
        "($a = ((($b + $c) * ($d - $e)) / (($f % $g) ** $h)))"
    );
    test_expression!(
        complex_shifts_and_bitwise,
        "$a = $b << $c & $d >> $e | $f",
        "($a = ((($b << $c) & ($d >> $e)) | $f))"
    );
    test_expression!(
        complex_double_ternary_and_coalesce,
        "$a = $b ? $c : $d ?? $e ? $f : $g",
        "($a = ( ( $b ? $c : ($d ?? $e) ) ? $f : $g ))"
    );
    test_expression!(
        complex_ternary_condition_with_logic,
        "$a = $b > $c && $d < $e ? $f : $g",
        "($a = ( (($b > $c) && ($d < $e)) ? $f : $g ))"
    );
    test_expression!(complex_instanceof_with_new, "$a = new C instanceof D", "($a = ((new C) instanceof D))");
    test_expression!(complex_yield_precedence, "$a = $b + yield $c * $d", "($a = ($b + (yield ($c * $d))))");
    test_expression!(complex_yield_from_precedence, "$a = $b and yield from $c", "(($a = $b) and (yield from $c))");
    test_expression!(complex_print_precedence, "$a = $b && print $c", "($a = ($b && (print $c)))");
    test_expression!(
        complex_very_long_chain_of_doom,
        "$a = $b + $c * $d > $e && $f & $g | $h ^ $i or $j = $k ?? $l",
        "(($a = ((($b + ($c * $d)) > $e) && (($f & $g) | ($h ^ $i)))) or ($j = ($k ?? $l)))"
    );
    test_expression!(complex_negation_and_bitwise_not, "$a = !~$b | $c", "($a = ((! (~ $b)) | $c))");
    test_expression!(special_throw_left_vs_and, "throw new E and $c", "(throw ((new E) and $c))");
    test_expression!(special_throw_right_vs_and, "$c and throw new E", "($c and (throw (new E)))");
    test_expression!(special_throw_left_vs_xor, "throw new E xor $c", "(throw ((new E) xor $c))");
    test_expression!(special_throw_right_vs_xor, "$c xor throw new E", "($c xor (throw (new E)))");
    test_expression!(special_throw_left_vs_or, "throw new E or $c", "(throw ((new E) or $c))");
    test_expression!(special_throw_right_vs_or, "$c or throw new E", "($c or (throw (new E)))");

    test_expression!(assignment_associativity_simple, "$a ?? $b %= $c", "($a ?? ($b %= $c))");
    test_expression!(
        assignment_associativity_complex,
        "$a >> $b ?? $c %= $d <=> $e",
        "(($a >> $b) ?? ($c %= ($d <=> $e)))"
    );
    test_expression!(assignment_associativity_with_unary, "$a ** --$b *= $c", "($a ** ((-- $b) *= $c))");
    test_expression!(assignment_associativity_pow, "$a ?? $b **= $c", "($a ?? ($b **= $c))");
    test_expression!(concat_lower_than_shift, "$a . $b << $c", "($a . ($b << $c))");
    test_expression!(shift_higher_than_concat, "$a << $b . $c", "(($a << $b) . $c)");
    test_expression!(concat_and_shift_mixed, "$a . $b << $c . $d", "(($a . ($b << $c)) . $d)");
    test_expression!(expr_1, "$e = $a ? $b : $c;", "($e = ( $a ? $b : $c ))");
    test_expression!(expr_2, "$e = $a ? $b : $c ? $d : $b;", "($e = ( ( $a ? $b : $c ) ? $d : $b ))");
    test_expression!(expr_3, "$f = $a ? $b : ($c ? $d : $b);", "($f = ( $a ? $b : ( $c ? $d : $b ) ))");
    test_expression!(expr_4, "$g = $a ? ($b ? $c : $d) : $b;", "($g = ( $a ? ( $b ? $c : $d ) : $b ))");
    test_expression!(expr_5, "$h = ($a ? $b : $c) ? $d : $b;", "($h = ( ( $a ? $b : $c ) ? $d : $b ))");
    test_expression!(
        expr_6,
        "$i = ($a ? $b : $c) ? ($d ? $a : $b) : $c;",
        "($i = ( ( $a ? $b : $c ) ? ( $d ? $a : $b ) : $c ))"
    );
    test_expression!(
        expr_7,
        "$j = $a ? ($b ? $c : $d) : ($c ? $d : $a);",
        "($j = ( $a ? ( $b ? $c : $d ) : ( $c ? $d : $a ) ))"
    );
    test_expression!(
        expr_8,
        "$k = ($a ? $b : $c) ? $d : ($c ? $a : $b);",
        "($k = ( ( $a ? $b : $c ) ? $d : ( $c ? $a : $b ) ))"
    );
    test_expression!(expr_9, "$l = $a ?: $b ?: $c ?: $d;", "($l = ((($a ?: $b) ?: $c) ?: $d))");
    test_expression!(expr_10, "$m = $a ?: ($b ?: ($c ?: $d));", "($m = ($a ?: ($b ?: ($c ?: $d))))");
    test_expression!(expr_11, "$n = ($a ?: $b) ?: ($c ?: $d);", "($n = (($a ?: $b) ?: ($c ?: $d)))");
    test_expression!(expr_12, "$o = ($a ?: $b) ?: $c ?: $d;", "($o = ((($a ?: $b) ?: $c) ?: $d))");
    test_expression!(expr_13, "$p = $a ?: ($b ?: $c) ?: $d;", "($p = (($a ?: ($b ?: $c)) ?: $d))");
    test_expression!(expr_14, "$q = $a ?: $b ?: ($c ?: $d);", "($q = (($a ?: $b) ?: ($c ?: $d)))");
    test_expression!(expr_15, "$r = $a ?: ($b ?: $c ?: $d);", "($r = ($a ?: (($b ?: $c) ?: $d)))");
    test_expression!(expr_16, "$s = ($a ?: $b ?: $c) ?: $d;", "($s = ((($a ?: $b) ?: $c) ?: $d))");
    test_expression!(expr_17, "$t = $a ? $b : $c ?: $d;", "($t = (( $a ? $b : $c ) ?: $d))");
    test_expression!(rand_0, "$a || $b & $c <=> ++$d - $e or $f", "(($a || ($b & ($c <=> ((++ $d) - $e)))) or $f)");
    test_expression!(rand_1, "$a << $b ?? --$c <=> $d && ++$e", "(($a << $b) ?? (((-- $c) <=> $d) && (++ $e)))");
    test_expression!(rand_2, "$a & $b && -$c ^ $d or $e > $f", "((($a & $b) && ((- $c) ^ $d)) or ($e > $f))");
    test_expression!(rand_4, "$a and $b ** $c and $d and $e ** $f", "((($a and ($b ** $c)) and $d) and ($e ** $f))");
    test_expression!(
        rand_5,
        "$a = $b != ++$c and --$d || $e || $f || ++$g",
        "(($a = ($b != (++ $c))) and ((((-- $d) || $e) || $f) || (++ $g)))"
    );
    test_expression!(rand_7, "$a & $b - $c && $d !== ++$e / $f", "(($a & ($b - $c)) && ($d !== ((++ $e) / $f)))");
    test_expression!(rand_8, "$a or $b >>= $c >> $d << $e | $f", "($a or ($b >>= ((($c >> $d) << $e) | $f)))");
    test_expression!(rand_9, "$a % +$b && +$c - $d << $e", "(($a % (+ $b)) && (((+ $c) - $d) << $e))");
    test_expression!(rand_10, "$a ?? $b == $c || $d or $e", "(($a ?? (($b == $c) || $d)) or $e)");
    test_expression!(rand_11, "$a / $b + $c ** $d && --$e", "((($a / $b) + ($c ** $d)) && (-- $e))");
    test_expression!(
        rand_12,
        "$a & -$b = $c > $d ^ $e xor $f && ++$g ?? $h",
        "(($a & (- ($b = (($c > $d) ^ $e)))) xor (($f && (++ $g)) ?? $h))"
    );
    test_expression!(rand_13, "$a xor $b | $c <= $d >> $e", "($a xor ($b | ($c <= ($d >> $e))))");
    test_expression!(
        rand_14,
        "$a !== $b & $c % $d + $e <= $f | $g xor $h",
        "(((($a !== $b) & ((($c % $d) + $e) <= $f)) | $g) xor $h)"
    );
    test_expression!(
        rand_15,
        "$a ?? +$b << $c or $d ^ ~$e | $f ** $g",
        "(($a ?? ((+ $b) << $c)) or (($d ^ (~ $e)) | ($f ** $g)))"
    );
    test_expression!(rand_16, "$a && $b ?? $c | $d || $e and $f", "((($a && $b) ?? (($c | $d) || $e)) and $f)");
    test_expression!(rand_17, "$a && $b < $c ?? $d and $e", "((($a && ($b < $c)) ?? $d) and $e)");
    test_expression!(
        rand_18,
        "$a and $b / $c xor $d && $e ** $f & $g & --$h & $i",
        "(($a and ($b / $c)) xor ($d && (((($e ** $f) & $g) & (-- $h)) & $i)))"
    );
    test_expression!(rand_19, "$a or $b >> $c << $d << $e", "($a or ((($b >> $c) << $d) << $e))");
    test_expression!(
        rand_20,
        "$a & $b and $c && $d and $e >> $f && $g << $h ?? --$i",
        "((($a & $b) and ($c && $d)) and ((($e >> $f) && ($g << $h)) ?? (-- $i)))"
    );
    test_expression!(rand_21, "$a <= $b & $c && ++$d . $e", "((($a <= $b) & $c) && ((++ $d) . $e))");
    test_expression!(
        rand_22,
        "$a <=> $b ^ @$c and $d xor $e << $f",
        "(((($a <=> $b) ^ (@ $c)) and $d) xor ($e << $f))"
    );
    test_expression!(
        rand_23,
        "$a xor $b and $c xor $d xor $e ?? $f <= $g && ~$h",
        "((($a xor ($b and $c)) xor $d) xor ($e ?? (($f <= $g) && (~ $h))))"
    );
    test_expression!(
        rand_24,
        "$a << $b != $c ** $d ** $e && $f === $g",
        "((($a << $b) != ($c ** ($d ** $e))) && ($f === $g))"
    );
    test_expression!(
        rand_25,
        "$a - $b ?? $c * $d && +$e <= ~$f ** --$g != $h",
        "(($a - $b) ?? (($c * $d) && (((+ $e) <= (~ ($f ** (-- $g)))) != $h)))"
    );
    test_expression!(
        rand_26,
        "$a - $b << $c && --$d ?? $e & $f *= $g .= --$h",
        "(((($a - $b) << $c) && (-- $d)) ?? ($e & ($f *= ($g .= (-- $h)))))"
    );
    test_expression!(rand_27, "$a ?? $b << $c & $d * $e * --$f", "($a ?? (($b << $c) & (($d * $e) * (-- $f))))");
    test_expression!(rand_29, "$a <=> $b & $c > $d <=> $e or -$f", "((($a <=> $b) & (($c > $d) <=> $e)) or (- $f))");
    test_expression!(
        rand_30,
        "$a xor $b xor $c !== @$d || $e &= $f xor $g ^ $h ?? $i",
        "((($a xor $b) xor (($c !== (@ $d)) || ($e &= $f))) xor (($g ^ $h) ?? $i))"
    );
    test_expression!(
        rand_31,
        "$a . $b or $c <= $d | @$e ** $f === +$g ** $h",
        "(($a . $b) or (($c <= $d) | ((@ ($e ** $f)) === (+ ($g ** $h)))))"
    );
    test_expression!(
        rand_32,
        "$a <=> $b and $c || ++$d . $e && ++$f",
        "(($a <=> $b) and ($c || (((++ $d) . $e) && (++ $f))))"
    );
    test_expression!(rand_33, "$a | $b ?? $c || $d or $e", "((($a | $b) ?? ($c || $d)) or $e)");
    test_expression!(rand_34, "$a + $b <<= $c | $d xor $e and $f", "(($a + ($b <<= ($c | $d))) xor ($e and $f))");
    test_expression!(rand_36, "$a > $b xor $c ^ $d >> $e <=> $f", "(($a > $b) xor ($c ^ (($d >> $e) <=> $f)))");
    test_expression!(rand_37, "$a & $b || $c ** $d **= $e xor $f", "((($a & $b) || ($c ** ($d **= $e))) xor $f)");
    test_expression!(rand_38, "$a and +$b || $c | $d xor $e || $f", "(($a and ((+ $b) || ($c | $d))) xor ($e || $f))");
    test_expression!(rand_39, "$a | $b ?? $c <= --$d xor $e", "((($a | $b) ?? ($c <= (-- $d))) xor $e)");
    test_expression!(rand_40, "$a <=> @$b < $c xor -$d | $e | $f", "(($a <=> ((@ $b) < $c)) xor (((- $d) | $e) | $f))");
    test_expression!(rand_41, "$a & $b .= $c and $d <=> $e", "(($a & ($b .= $c)) and ($d <=> $e))");
    test_expression!(
        rand_42,
        "$a <=> $b * -$c ^ $d or $e ** ++$f || $g ** $h",
        "((($a <=> ($b * (- $c))) ^ $d) or (($e ** (++ $f)) || ($g ** $h)))"
    );
    test_expression!(
        rand_44,
        "$a or $b ?? --$c ** $d &= $e | $f ?? $g || $h <=> $i",
        "($a or ($b ?? ((-- $c) ** ($d &= (($e | $f) ?? ($g || ($h <=> $i)))))))"
    );
    test_expression!(
        rand_46,
        "$a <= $b <<= --$c >> $d ^ --$e <=> $f & $g != $h & $i",
        "($a <= ($b <<= (((-- $c) >> $d) ^ ((((-- $e) <=> $f) & ($g != $h)) & $i))))"
    );
    test_expression!(rand_47, "$a % --$b * $c and $d and $e && $f", "(((($a % (-- $b)) * $c) and $d) and ($e && $f))");
    test_expression!(rand_48, "$a and -$b && $c <=> $d + $e", "($a and ((- $b) && ($c <=> ($d + $e))))");
    test_expression!(
        rand_49,
        "$a . $b && $c && $d | $e <=> $f and ++$g && $h ** --$i",
        "(((($a . $b) && $c) && ($d | ($e <=> $f))) and ((++ $g) && ($h ** (-- $i))))"
    );
    test_expression!(
        rand_50,
        "$a >> $b and $c and -$d << $e ** $f || $g ?? $h >= $i",
        "((($a >> $b) and $c) and ((((- $d) << ($e ** $f)) || $g) ?? ($h >= $i)))"
    );
    test_expression!(
        rand_51,
        "$a or $b or $c && $d * $e ?? $f || !$g or ~$h ^ $i",
        "((($a or $b) or (($c && ($d * $e)) ?? ($f || (! $g)))) or ((~ $h) ^ $i))"
    );
    test_expression!(
        rand_52,
        "$a >> $b && $c <= $d <=> $e or $f -= $g",
        "((($a >> $b) && (($c <= $d) <=> $e)) or ($f -= $g))"
    );
    test_expression!(
        rand_54,
        "$a ?? $b | $c && $d ^ $e || $f * $g /= $h * $i",
        "($a ?? ((($b | $c) && ($d ^ $e)) || ($f * ($g /= ($h * $i)))))"
    );
    test_expression!(
        rand_55,
        "$a << $b <= $c | $d or $e <<= $f < !$g",
        "(((($a << $b) <= $c) | $d) or ($e <<= ($f < (! $g))))"
    );
    test_expression!(rand_56, "$a ** $b + $c === ++$d | $e & $f", "(((($a ** $b) + $c) === (++ $d)) | ($e & $f))");
    test_expression!(
        rand_57,
        "$a <=> $b . $c xor $d ??= $e != $f || $g ** $h",
        "(($a <=> ($b . $c)) xor ($d ??= (($e != $f) || ($g ** $h))))"
    );
    test_expression!(
        rand_58,
        "$a ** $b | $c && $d ?? --$e xor ++$f >> $g",
        "((((($a ** $b) | $c) && $d) ?? (-- $e)) xor ((++ $f) >> $g))"
    );
    test_expression!(rand_59, "$a != $b / $c >> $d ** $e ** $f", "($a != (($b / $c) >> ($d ** ($e ** $f))))");
    test_expression!(rand_60, "$a <= $b ??= $c * $d ?? $e", "($a <= ($b ??= (($c * $d) ?? $e)))");
    test_expression!(rand_61, "$a or $b ^ $c or $d <<= $e", "(($a or ($b ^ $c)) or ($d <<= $e))");
    test_expression!(
        rand_62,
        "$a << $b % $c << $d | $e / $f != $g || ++$h",
        "(((($a << ($b % $c)) << $d) | (($e / $f) != $g)) || (++ $h))"
    );
    test_expression!(rand_63, "$a & $b ** $c xor $d === --$e", "(($a & ($b ** $c)) xor ($d === (-- $e)))");
    test_expression!(
        rand_64,
        "$a >> ~$b or --$c && $d ** $e - $f >> $g",
        "(($a >> (~ $b)) or ((-- $c) && ((($d ** $e) - $f) >> $g)))"
    );
    test_expression!(
        rand_65,
        "$a & $b ^= ++$c && $d or $e or ++$f - $g % !$h ** $i",
        "((($a & ($b ^= ((++ $c) && $d))) or $e) or ((++ $f) - ($g % (! ($h ** $i)))))"
    );
    test_expression!(rand_66, "$a && $b & $c & $d and $e xor ++$f", "((($a && (($b & $c) & $d)) and $e) xor (++ $f))");
    test_expression!(
        rand_68,
        "$a >> -$b & $c xor $d ?? $e <=> $f xor @$g . $h << !$i",
        "(((($a >> (- $b)) & $c) xor ($d ?? ($e <=> $f))) xor ((@ $g) . ($h << (! $i))))"
    );
    test_expression!(
        rand_69,
        "$a >> --$b ?? $c ^ $d && $e ?? $f %= $g >> ++$h <=> $i",
        "(($a >> (-- $b)) ?? ((($c ^ $d) && $e) ?? ($f %= (($g >> (++ $h)) <=> $i))))"
    );
    test_expression!(
        rand_70,
        "$a || $b || ++$c & $d + $e && $f != $g & ~$h",
        "(($a || $b) || (((++ $c) & ($d + $e)) && (($f != $g) & (~ $h))))"
    );
    test_expression!(
        rand_71,
        "$a or $b % $c ?? $d and ++$e or !$f && $g < $h + $i",
        "(($a or ((($b % $c) ?? $d) and (++ $e))) or ((! $f) && ($g < ($h + $i))))"
    );
    test_expression!(
        rand_72,
        "$a && $b && $c ^ --$d | ++$e << $f . -$g",
        "(($a && $b) && (($c ^ (-- $d)) | (((++ $e) << $f) . (- $g))))"
    );
    test_expression!(
        rand_74,
        "$a >> $b ^ $c + $d .= $e | $f = $g > $h <<= $i",
        "(($a >> $b) ^ ($c + ($d .= ($e | ($f = ($g > ($h <<= $i)))))))"
    );
    test_expression!(
        rand_75,
        "$a / $b & $c ?? $d | $e << $f %= $g & $h <=> $i",
        "((($a / $b) & $c) ?? ($d | ($e << ($f %= ($g & ($h <=> $i))))))"
    );
    test_expression!(rand_76, "$a xor $b = $c or $d || @$e", "(($a xor ($b = $c)) or ($d || (@ $e)))");
    test_expression!(
        rand_78,
        "$a - $b xor $c or $d = $e xor $f + $g xor $h || $i",
        "((($a - $b) xor $c) or ((($d = $e) xor ($f + $g)) xor ($h || $i)))"
    );
    test_expression!(rand_79, "$a xor $b xor $c % $d || $e < $f", "(($a xor $b) xor (($c % $d) || ($e < $f)))");
    test_expression!(rand_80, "$a << $b xor $c && $d ?? $e xor $f", "((($a << $b) xor (($c && $d) ?? $e)) xor $f)");
    test_expression!(
        rand_82,
        "$a || $b <=> -$c ** $d >> $e ** $f or $g and $h",
        "(($a || ($b <=> ((- ($c ** $d)) >> ($e ** $f)))) or ($g and $h))"
    );
    test_expression!(
        rand_83,
        "$a ^ $b and $c /= $d & $e - $f and !$g >> $h <=> $i",
        "((($a ^ $b) and ($c /= ($d & ($e - $f)))) and (((! $g) >> $h) <=> $i))"
    );
    test_expression!(rand_84, "$a xor $b || $c - $d and $e", "($a xor (($b || ($c - $d)) and $e))");
    test_expression!(
        rand_85,
        "$a >> $b && $c & $d != $e ** $f xor $g",
        "((($a >> $b) && ($c & ($d != ($e ** $f)))) xor $g)"
    );
    test_expression!(rand_86, "$a .= $b = $c || ~$d < $e", "($a .= ($b = ($c || ((~ $d) < $e))))");
    test_expression!(
        rand_87,
        "$a *= $b & -$c | ++$d ?? --$e ** $f",
        "($a *= ((($b & (- $c)) | (++ $d)) ?? ((-- $e) ** $f)))"
    );
    test_expression!(
        rand_88,
        "$a + $b |= $c & $d = $e ^ +$f . $g",
        "($a + ($b |= ($c & ($d = ($e ^ ((+ $f) . $g))))))"
    );
    test_expression!(rand_89, "$a > $b - $c ^ $d or --$e", "((($a > ($b - $c)) ^ $d) or (-- $e))");
    test_expression!(rand_90, "$a >= $b or $c ??= ++$d ^ $e ?? $f", "(($a >= $b) or ($c ??= (((++ $d) ^ $e) ?? $f)))");
    test_expression!(
        rand_91,
        "$a xor $b >= $c and !$d != $e | $f || $g ** +$h < $i",
        "($a xor (($b >= $c) and ((((! $d) != $e) | $f) || (($g ** (+ $h)) < $i))))"
    );
    test_expression!(rand_92, "$a ^ $b ?? $c **= $d & $e != $f", "(($a ^ $b) ?? ($c **= ($d & ($e != $f))))");
    test_expression!(
        rand_93,
        "$a ** $b * $c >> $d xor $e ??= -$f ?? --$g === $h & $i",
        "(((($a ** $b) * $c) >> $d) xor ($e ??= ((- $f) ?? (((-- $g) === $h) & $i))))"
    );
    test_expression!(rand_95, "$a or $b or $c % $d << $e", "(($a or $b) or (($c % $d) << $e))");
    test_expression!(rand_98, "$a xor $b === $c || $d >= ++$e", "($a xor (($b === $c) || ($d >= (++ $e))))");
    test_expression!(
        rand_99,
        "$a ?? $b or $c & $d > !$e xor @$f ^ $g && $h",
        "(($a ?? $b) or (($c & ($d > (! $e))) xor (((@ $f) ^ $g) && $h)))"
    );
    test_expression!(
        rand_100,
        "$a <=> -$b %= $c && $d . +$e |= --$f",
        "($a <=> (- ($b %= ($c && ($d . (+ ($e |= (-- $f))))))))"
    );
    test_expression!(rand_101, "$a ^ @$b ^ $c << $d << $e", "(($a ^ (@ $b)) ^ (($c << $d) << $e))");
    test_expression!(rand_102, "$a and $b - $c <=> $d or $e", "(($a and (($b - $c) <=> $d)) or $e)");
    test_expression!(
        rand_103,
        "$a or $b and $c | $d -= ++$e < $f <=> $g",
        "($a or ($b and ($c | ($d -= (((++ $e) < $f) <=> $g)))))"
    );
    test_expression!(rand_104, "$a || $b &= $c & $d or $e ^ $f", "(($a || ($b &= ($c & $d))) or ($e ^ $f))");
    test_expression!(
        rand_106,
        "$a ^= $b ^ @$c && $d << $e . $f * $g",
        "($a ^= (($b ^ (@ $c)) && (($d << $e) . ($f * $g))))"
    );
    test_expression!(
        rand_107,
        "$a & $b ** $c xor $d and $e && ++$f != $g xor +$h && $i",
        "((($a & ($b ** $c)) xor ($d and ($e && ((++ $f) != $g)))) xor ((+ $h) && $i))"
    );
    test_expression!(
        rand_108,
        "$a ** $b xor $c % ++$d ** --$e ?? $f",
        "(($a ** $b) xor (($c % ((++ $d) ** (-- $e))) ?? $f))"
    );
    test_expression!(rand_109, "$a ?? $b ** $c xor $d ** @$e", "(($a ?? ($b ** $c)) xor ($d ** (@ $e)))");
    test_expression!(rand_110, "$a = $b << !$c && $d ^ $e", "($a = (($b << (! $c)) && ($d ^ $e)))");
    test_expression!(rand_112, "$a & $b ** $c <=> $d <<= $e += $f", "($a & (($b ** $c) <=> ($d <<= ($e += $f))))");
    test_expression!(
        rand_113,
        "$a or $b <=> $c + $d && $e xor $f && ~$g ?? $h << $i",
        "($a or ((($b <=> ($c + $d)) && $e) xor (($f && (~ $g)) ?? ($h << $i))))"
    );
    test_expression!(
        rand_114,
        "$a ** $b << $c / $d or $e and $f ^ $g",
        "((($a ** $b) << ($c / $d)) or ($e and ($f ^ $g)))"
    );
    test_expression!(
        rand_115,
        "$a / $b | $c or $d >> $e && $f & $g << $h + !$i",
        "((($a / $b) | $c) or (($d >> $e) && ($f & ($g << ($h + (! $i))))))"
    );
    test_expression!(
        rand_116,
        "$a **= $b or $c * +$d . --$e and $f",
        "(($a **= $b) or ((($c * (+ $d)) . (-- $e)) and $f))"
    );
    test_expression!(
        rand_117,
        "$a !== $b << $c && $d & $e <=> $f xor $g",
        "((($a !== ($b << $c)) && ($d & ($e <=> $f))) xor $g)"
    );
    test_expression!(rand_118, "$a || $b . $c | $d ?? $e ?? @$f", "(($a || (($b . $c) | $d)) ?? ($e ?? (@ $f)))");
    test_expression!(rand_119, "$a <=> $b + $c xor +$d < $e & $f", "(($a <=> ($b + $c)) xor (((+ $d) < $e) & $f))");
    test_expression!(
        rand_120,
        "$a or $b ?? --$c & $d + $e ?? $f ^ $g . $h",
        "($a or ($b ?? (((-- $c) & ($d + $e)) ?? ($f ^ ($g . $h)))))"
    );
    test_expression!(rand_121, "$a and $b * $c != $d ** $e", "($a and (($b * $c) != ($d ** $e)))");
    test_expression!(
        rand_122,
        "$a ?? $b and $c ** $d and $e || $f && $g ?? $h >> $i",
        "((($a ?? $b) and ($c ** $d)) and (($e || ($f && $g)) ?? ($h >> $i)))"
    );
    test_expression!(
        rand_123,
        "$a / $b ^ $c % $d /= --$e && $f << $g < $h",
        "(($a / $b) ^ ($c % ($d /= ((-- $e) && (($f << $g) < $h)))))"
    );
    test_expression!(
        rand_124,
        "$a ^ $b **= $c . $d << $e != $f ?? $g xor ~$h and $i",
        "(($a ^ ($b **= ((($c . ($d << $e)) != $f) ?? $g))) xor ((~ $h) and $i))"
    );
    test_expression!(rand_125, "$a ^ $b >>= $c > $d or $e > $f", "(($a ^ ($b >>= ($c > $d))) or ($e > $f))");
    test_expression!(
        rand_126,
        "$a xor $b <=> $c | $d or $e or $f >> $g <= --$h ^ $i",
        "((($a xor (($b <=> $c) | $d)) or $e) or ((($f >> $g) <= (-- $h)) ^ $i))"
    );
    test_expression!(rand_127, "$a & $b ?? $c || $d ^ $e xor $f", "((($a & $b) ?? ($c || ($d ^ $e))) xor $f)");
    test_expression!(
        rand_129,
        "$a xor $b | $c ?? $d ** $e .= $f xor $g == $h xor $i",
        "((($a xor (($b | $c) ?? ($d ** ($e .= $f)))) xor ($g == $h)) xor $i)"
    );
    test_expression!(rand_130, "$a * $b = $c **= $d ^ $e * $f", "($a * ($b = ($c **= ($d ^ ($e * $f)))))");
    test_expression!(rand_131, "$a | $b . $c !== $d or ++$e == $f", "(($a | (($b . $c) !== $d)) or ((++ $e) == $f))");
    test_expression!(
        rand_132,
        "$a || $b ** $c >> $d ^ $e != -$f && $g ** $h + $i",
        "($a || (((($b ** $c) >> $d) ^ ($e != (- $f))) && (($g ** $h) + $i)))"
    );
    test_expression!(rand_133, "$a or $b - $c >> $d & $e", "($a or ((($b - $c) >> $d) & $e))");
    test_expression!(rand_134, "$a && $b ** $c & $d ^ ++$e", "($a && ((($b ** $c) & $d) ^ (++ $e)))");
    test_expression!(
        rand_136,
        "$a <=> $b << $c | $d <=> $e ** $f >= $g | $h ?? $i",
        "(((($a <=> ($b << $c)) | ($d <=> (($e ** $f) >= $g))) | $h) ?? $i)"
    );
    test_expression!(rand_138, "$a >> $b * $c and -$d ^ $e xor $f", "((($a >> ($b * $c)) and ((- $d) ^ $e)) xor $f)");
    test_expression!(rand_139, "$a ** $b / $c && $d and $e", "(((($a ** $b) / $c) && $d) and $e)");
    test_expression!(
        rand_140,
        "$a and $b and $c && $d ?? $e | !$f + $g",
        "(($a and $b) and (($c && $d) ?? ($e | ((! $f) + $g))))"
    );
    test_expression!(rand_141, "$a % $b ** $c % $d >> $e", "((($a % ($b ** $c)) % $d) >> $e)");
    test_expression!(
        rand_142,
        "$a ?? ~$b && $c | $d <=> $e ** $f and $g or ~$h | $i",
        "((($a ?? ((~ $b) && ($c | ($d <=> ($e ** $f))))) and $g) or ((~ $h) | $i))"
    );
    test_expression!(
        rand_143,
        "$a xor $b ** $c ** $d | $e ^= $f * ~$g && !$h xor +$i",
        "(($a xor (($b ** ($c ** $d)) | ($e ^= (($f * (~ $g)) && (! $h))))) xor (+ $i))"
    );
    test_expression!(rand_144, "$a && $b %= $c ^ $d ** $e", "($a && ($b %= ($c ^ ($d ** $e))))");
    test_expression!(rand_145, "$a ** $b ?? $c == $d ** $e", "(($a ** $b) ?? ($c == ($d ** $e)))");
    test_expression!(
        rand_146,
        "$a /= --$b ^ $c / $d ?? ++$e >= $f || $g && --$h == $i",
        "($a /= (((-- $b) ^ ($c / $d)) ?? (((++ $e) >= $f) || ($g && ((-- $h) == $i)))))"
    );
    test_expression!(rand_147, "$a && $b && $c / $d && $e", "((($a && $b) && ($c / $d)) && $e)");
    test_expression!(rand_148, "$a ** $b ^ $c | +$d -= $e & $f", "((($a ** $b) ^ $c) | (+ ($d -= ($e & $f))))");
    test_expression!(
        rand_149,
        "$a /= ++$b ^ $c ^ $d >> $e %= $f && $g",
        "($a /= (((++ $b) ^ $c) ^ ($d >> ($e %= ($f && $g)))))"
    );
    test_expression!(
        rand_150,
        "$a and $b .= $c . --$d <=> @$e /= $f << ++$g ?? $h",
        "($a and ($b .= (($c . (-- $d)) <=> (@ ($e /= (($f << (++ $g)) ?? $h))))))"
    );
    test_expression!(rand_151, "$a <=> $b + --$c and $d | $e or $f", "((($a <=> ($b + (-- $c))) and ($d | $e)) or $f)");
    test_expression!(rand_152, "$a -= $b and $c or $d != $e", "((($a -= $b) and $c) or ($d != $e))");
    test_expression!(
        rand_153,
        "$a xor $b = $c | ~$d or +$e or $f or -$g >> $h",
        "(((($a xor ($b = ($c | (~ $d)))) or (+ $e)) or $f) or ((- $g) >> $h))"
    );
    test_expression!(rand_154, "$a or $b << $c and $d != $e or $f", "(($a or (($b << $c) and ($d != $e))) or $f)");
    test_expression!(
        rand_155,
        "$a ?? $b & $c & ~$d >> $e ^ $f >> $g",
        "($a ?? ((($b & $c) & ((~ $d) >> $e)) ^ ($f >> $g)))"
    );
    test_expression!(
        rand_156,
        "$a xor $b & --$c << $d && $e ^ --$f ** ++$g % $h",
        "($a xor (($b & ((-- $c) << $d)) && ($e ^ (((-- $f) ** (++ $g)) % $h))))"
    );
    test_expression!(
        rand_157,
        "$a and --$b <=> $c xor $d ?? $e and $f ** $g",
        "(($a and ((-- $b) <=> $c)) xor (($d ?? $e) and ($f ** $g)))"
    );
    test_expression!(rand_158, "$a ^ --$b ?? $c || $d >> $e", "(($a ^ (-- $b)) ?? ($c || ($d >> $e)))");
    test_expression!(rand_159, "$a = $b xor $c & $d && -$e >> $f", "(($a = $b) xor (($c & $d) && ((- $e) >> $f)))");
    test_expression!(
        rand_160,
        "$a + !$b ** ~$c ^ $d % $e * $f != $g",
        "(($a + (! ($b ** (~ $c)))) ^ ((($d % $e) * $f) != $g))"
    );
    test_expression!(
        rand_161,
        "$a - $b or $c + $d >> $e + $f ** $g & $h ?? $i",
        "(($a - $b) or (((($c + $d) >> ($e + ($f ** $g))) & $h) ?? $i))"
    );
    test_expression!(
        rand_162,
        "$a % $b ** --$c <=> $d & $e < $f ?? $g ?? $h",
        "(((($a % ($b ** (-- $c))) <=> $d) & ($e < $f)) ?? ($g ?? $h))"
    );
    test_expression!(
        rand_163,
        "$a && $b < $c | ++$d or ++$e ^ $f",
        "(($a && (($b < $c) | (++ $d))) or ((++ $e) ^ $f))"
    );
    test_expression!(rand_164, "$a && $b | $c > $d . ~$e", "($a && ($b | ($c > ($d . (~ $e)))))");
    test_expression!(
        rand_165,
        "$a *= $b & $c ** $d && -$e && +$f > $g | $h",
        "($a *= ((($b & ($c ** $d)) && (- $e)) && (((+ $f) > $g) | $h)))"
    );
    test_expression!(rand_167, "$a ^ $b <=> $c && $d === $e & $f", "(($a ^ ($b <=> $c)) && (($d === $e) & $f))");
    test_expression!(rand_168, "$a && $b |= $c ^ $d && $e", "($a && ($b |= (($c ^ $d) && $e)))");
    test_expression!(
        rand_169,
        "$a ** -$b ^ $c or $d xor ~$e + $f xor $g",
        "((($a ** (- $b)) ^ $c) or (($d xor ((~ $e) + $f)) xor $g))"
    );
    test_expression!(
        rand_170,
        "$a | $b && ++$c | ++$d . $e & $f && $g + $h || $i",
        "(((($a | $b) && ((++ $c) | (((++ $d) . $e) & $f))) && ($g + $h)) || $i)"
    );
    test_expression!(rand_171, "$a ^ $b / @$c | $d += --$e", "(($a ^ ($b / (@ $c))) | ($d += (-- $e)))");
    test_expression!(
        rand_172,
        "$a or $b <=> $c / $d | $e / $f | $g",
        "($a or ((($b <=> ($c / $d)) | ($e / $f)) | $g))"
    );
    test_expression!(
        rand_174,
        "$a or $b && $c <= $d || $e | -$f ^ $g !== $h or $i",
        "(($a or (($b && ($c <= $d)) || ($e | ((- $f) ^ ($g !== $h))))) or $i)"
    );
    test_expression!(rand_175, "$a || $b >> $c ^ $d >> $e | $f", "($a || ((($b >> $c) ^ ($d >> $e)) | $f))");
    test_expression!(
        rand_176,
        "$a << ~$b & $c | $d xor $e ** $f xor $g",
        "((((($a << (~ $b)) & $c) | $d) xor ($e ** $f)) xor $g)"
    );
    test_expression!(rand_177, "$a or ++$b >= $c **= $d << $e", "($a or ((++ $b) >= ($c **= ($d << $e))))");
    test_expression!(rand_178, "$a % $b ** $c && $d . $e", "(($a % ($b ** $c)) && ($d . $e))");
    test_expression!(rand_179, "$a xor $b + $c <=> $d or $e", "(($a xor (($b + $c) <=> $d)) or $e)");
    test_expression!(
        rand_180,
        "$a | $b > $c and --$d or $e ^ $f ^ $g ?? $h",
        "((($a | ($b > $c)) and (-- $d)) or ((($e ^ $f) ^ $g) ?? $h))"
    );
    test_expression!(
        rand_181,
        "$a ^ $b && $c && $d -= --$e & $f and $g",
        "(((($a ^ $b) && $c) && ($d -= ((-- $e) & $f))) and $g)"
    );
    test_expression!(rand_182, "$a <=> $b /= +$c >= $d >> $e", "($a <=> ($b /= ((+ $c) >= ($d >> $e))))");
    test_expression!(rand_183, "$a || $b . $c * $d and $e << --$f", "(($a || ($b . ($c * $d))) and ($e << (-- $f)))");
    test_expression!(rand_184, "$a + $b or $c + $d || $e", "(($a + $b) or (($c + $d) || $e))");
    test_expression!(
        rand_186,
        "$a xor $b >> $c / $d == $e ?? --$f !== ++$g",
        "($a xor ((($b >> ($c / $d)) == $e) ?? ((-- $f) !== (++ $g))))"
    );
    test_expression!(
        rand_187,
        "$a & $b xor -$c << $d -= +$e && $f <=> $g",
        "(($a & $b) xor ((- $c) << ($d -= ((+ $e) && ($f <=> $g)))))"
    );
    test_expression!(rand_188, "$a += $b or $c << $d and $e ^ $f", "(($a += $b) or (($c << $d) and ($e ^ $f)))");
    test_expression!(
        rand_190,
        "$a | $b ^ !$c xor !$d % ++$e <=> $f ^ $g | $h ** !$i",
        "(($a | ($b ^ (! $c))) xor (((((! $d) % (++ $e)) <=> $f) ^ $g) | ($h ** (! $i))))"
    );
    test_expression!(
        rand_191,
        "$a & $b - +$c xor $d or $e ?? $f === $g | $h **= $i",
        "((($a & ($b - (+ $c))) xor $d) or ($e ?? (($f === $g) | ($h **= $i))))"
    );
    test_expression!(
        rand_192,
        "$a and $b or ++$c <=> $d - $e or $f & ++$g <=> $h",
        "((($a and $b) or ((++ $c) <=> ($d - $e))) or ($f & ((++ $g) <=> $h)))"
    );
    test_expression!(rand_193, "$a || $b == ~$c - $d | $e | $f", "($a || ((($b == ((~ $c) - $d)) | $e) | $f))");
    test_expression!(
        rand_194,
        "$a ^ $b && $c ?? $d and $e >= $f ^ $g && $h",
        "(((($a ^ $b) && $c) ?? $d) and ((($e >= $f) ^ $g) && $h))"
    );
    test_expression!(rand_195, "$a || $b != $c xor $d ** $e", "(($a || ($b != $c)) xor ($d ** $e))");
    test_expression!(
        rand_196,
        "$a xor $b || $c & $d xor $e <=> --$f ?? ~$g",
        "(($a xor ($b || ($c & $d))) xor (($e <=> (-- $f)) ?? (~ $g)))"
    );
    test_expression!(
        rand_197,
        "$a >> $b and ++$c >> $d ?? !$e . $f ^ $g <= $h && $i",
        "(($a >> $b) and (((++ $c) >> $d) ?? ((((! $e) . $f) ^ ($g <= $h)) && $i)))"
    );
    test_expression!(
        rand_198,
        "$a **= --$b and $c xor $d & $e ^ $f xor $g != $h",
        "(((($a **= (-- $b)) and $c) xor (($d & $e) ^ $f)) xor ($g != $h))"
    );
    test_expression!(rand_199, "$a or $b || $c ** $d >= $e", "($a or ($b || (($c ** $d) >= $e)))");

    smoke_test!(closing_tag_echo_tag, "<?= $a ?> <?= $b;");

    // Keywords in array access within string interpolation should be treated as identifiers
    smoke_test!(keyword_class_in_string_array_access, "<?php echo \"$arr[class]\";");
    smoke_test!(keyword_interface_in_string_array_access, "<?php echo \"$arr[interface]\";");
    smoke_test!(keyword_function_in_string_array_access, "<?php echo \"$arr[function]\";");
    smoke_test!(keyword_namespace_in_string_array_access, "<?php echo \"$arr[namespace]\";");
    smoke_test!(keyword_if_in_string_array_access, "<?php echo \"$arr[if]\";");
    smoke_test!(keyword_return_in_string_array_access, "<?php echo \"$arr[return]\";");
    smoke_test!(keyword_trait_in_string_array_access, "<?php echo \"$arr[trait]\";");
    smoke_test!(keyword_abstract_in_string_array_access, "<?php echo \"$arr[abstract]\";");
    smoke_test!(keyword_final_in_string_array_access, "<?php echo \"$arr[final]\";");
    smoke_test!(keyword_public_in_string_array_access, "<?php echo \"$arr[public]\";");
    smoke_test!(keyword_private_in_string_array_access, "<?php echo \"$arr[private]\";");
    smoke_test!(keyword_protected_in_string_array_access, "<?php echo \"$arr[protected]\";");

    // Namespaced class constants in braced string interpolation
    smoke_test!(namespaced_constant_in_braced_string_interpolation, r#"<?php echo "{$arr[A\B::VALUE]}";"#);
    smoke_test!(fully_qualified_constant_in_braced_string_interpolation, r#"<?php echo "{$arr[\Foo\Bar::VALUE]}";"#);
    smoke_test!(deeply_qualified_constant_in_braced_string_interpolation, r#"<?php echo "{$arr[A\B\C\D::VALUE]}";"#);
    smoke_test!(namespaced_static_method_in_braced_string_interpolation, r#"<?php echo "{$arr[A\B::method()]}";"#);

    smoke_test!(fcc_function, "<?php foo(...);");
    smoke_test!(fcc_method, "<?php $obj->method(...);");
    smoke_test!(fcc_static_method, "<?php Foo::method(...);");
    smoke_test!(fcc_clone, "<?php clone(...);");

    smoke_test!(pfa_single_placeholder, "<?php foo(?);");
    smoke_test!(pfa_single_variadic, "<?php bar(...);");
    smoke_test!(pfa_two_placeholders, "<?php foo(?, ?);");
    smoke_test!(pfa_three_placeholders, "<?php foo(?, ?, ?);");
    smoke_test!(pfa_mixed_value_placeholder, "<?php foo(1, ?);");
    smoke_test!(pfa_mixed_placeholder_value, "<?php foo(?, 2);");
    smoke_test!(pfa_mixed_complex, "<?php foo(1, ?, 3, ?);");
    smoke_test!(pfa_mixed_with_vars, "<?php foo($x, ?, $y, ?);");
    smoke_test!(pfa_named_args_only, "<?php foo(a: 1, b: 2);");
    smoke_test!(pfa_positional_then_named, "<?php foo(?, a: 2);");
    smoke_test!(pfa_positional_multiple_named, "<?php foo(1, ?, a: 3, b: 4);");
    smoke_test!(pfa_named_placeholder_single, "<?php foo(a: ?);");
    smoke_test!(pfa_named_placeholder_multiple, "<?php foo(a: ?, b: ?);");
    smoke_test!(pfa_named_mixed, "<?php foo(a: 1, b: ?);");
    smoke_test!(pfa_named_mixed_reverse, "<?php foo(a: ?, b: 2);");
    smoke_test!(pfa_positional_named_placeholder, "<?php foo(?, a: ?, b: 2);");
    smoke_test!(pfa_trailing_variadic_simple, "<?php foo(1, ...);");
    smoke_test!(pfa_placeholder_variadic, "<?php foo(?, ...);");
    smoke_test!(pfa_mixed_variadic, "<?php foo(1, ?, ...);");
    smoke_test!(pfa_named_variadic, "<?php foo(a: 1, ...);");
    smoke_test!(pfa_full_mix, "<?php foo(1, ?, a: 2, b: ?, ...);");
    smoke_test!(pfa_method_placeholder, "<?php $obj->method(?);");
    smoke_test!(pfa_method_mixed, "<?php $obj->method(1, ?);");
    smoke_test!(pfa_method_named, "<?php $obj->method(a: ?);");
    smoke_test!(pfa_method_variadic, "<?php $obj->method(?, ...);");
    smoke_test!(pfa_static_placeholder, "<?php Foo::bar(?);");
    smoke_test!(pfa_static_mixed, "<?php Foo::bar(?, 2, ?);");
    smoke_test!(pfa_static_named, "<?php Foo::bar(a: ?, b: 2);");
    smoke_test!(pfa_static_variadic, "<?php Foo::bar(1, ...);");
    smoke_test!(pfa_unpacking_positional, "<?php foo(...$args);");
    smoke_test!(pfa_unpacking_mixed, "<?php foo(?, ...$args);");
    smoke_test!(pfa_unpacking_named, "<?php foo(a: 1, ...$args);");
    smoke_test!(pfa_clone_placeholder, "<?php clone(?);");
    smoke_test!(pfa_clone_mixed, "<?php clone(?, ...);");
    smoke_test!(pfa_nested_call, "<?php foo(bar(?))(?);");
    smoke_test!(pfa_chained, "<?php $obj->method(?)->bindTo(?);");
    smoke_test!(pfa_array_element, "<?php $arr[0](?);");
    smoke_test!(binary_prefix_single_quoted, "<?php echo b'hello';");
    smoke_test!(binary_prefix_single_quoted_upper, "<?php echo B'hello';");
    smoke_test!(binary_prefix_double_quoted, "<?php echo b\"hello\";");
    smoke_test!(binary_prefix_double_quoted_upper, "<?php echo B\"hello\";");
    smoke_test!(binary_prefix_double_quoted_interpolated, "<?php echo b\"hello $name\";");
    smoke_test!(binary_prefix_heredoc, "<?php echo b<<<EOT\nhello\nEOT;");
    smoke_test!(binary_prefix_heredoc_double_quoted, "<?php echo b<<<\"EOT\"\nhello\nEOT;");
    smoke_test!(non_ascii_heredoc_label, "<?php echo <<<É\nhello $é\nÉ;");
    smoke_test!(non_ascii_double_quoted_heredoc_label, "<?php echo <<<\"É\"\nhello\nÉ;");
    smoke_test!(non_ascii_nowdoc_label, "<?php echo <<<'É'\nhello\nÉ;");
    smoke_test!(binary_prefix_nowdoc, "<?php echo b<<<'EOT'\nhello\nEOT;");
    smoke_test!(binary_prefix_escape_sequences, "<?php echo b\"hello\\nworld\";");
    smoke_test!(binary_prefix_single_quoted_escape, "<?php echo b'hello\\'world';");
    smoke_test!(issue_1713_nullsafe_in_interpolated_string, "<?php \"$a?->b\";");
    smoke_test!(issue_1713_property_in_interpolated_baseline, "<?php \"$a->b\";");
    smoke_test!(issue_1713_exit_first_class_callable, "<?php exit(...);");
    smoke_test!(issue_1713_die_first_class_callable, "<?php die(...);");
    smoke_test!(issue_1713_die_partial_application, "<?php die(1, ?);");
    smoke_test!(issue_1713_exit_partial_application_variadic, "<?php exit(1, ?, ...);");
    smoke_test!(issue_1713_match_trailing_comma, "<?php $value = match (1) { 0, 1, => 'Foo', default, => 'Bar', };");
    smoke_test!(issue_1713_yield_unary_minus, "<?php function gen() { yield * -1; }");

    test_expression!(clone_paren_property, "clone (new Bar)->z", "(clone ((new Bar)->z))");
    test_expression!(clone_paren_property_chain, "clone (new Bar)->z->w", "(clone (((new Bar)->z)->w))");
    test_expression!(clone_paren_method_call, "clone (new Bar)->z()", "(clone ((new Bar)->z()))");
    test_expression!(clone_paren_nullsafe_property, "clone ($a)?->b", "(clone ($a?->b))");
    test_expression!(clone_paren_variable_property, "clone ($a)->b", "(clone ($a->b))");
    test_expression!(clone_property_chain, "clone $a->b->c", "(clone (($a->b)->c))");
    test_expression!(clone_method_call, "clone $a->b()", "(clone ($a->b()))");
    test_expression!(clone_paren_then_add, "clone ($a) + 1", "((clone $a) + 1)");
    test_expression!(clone_bare_then_add, "clone $a + 1", "((clone $a) + 1)");
    test_expression!(clone_paren_only, "clone ($a)", "(clone $a)");
    test_expression!(clone_named_argument, "clone(object: $a)", "(clone())");

    smoke_test!(clone_paren_property_smoke, "<?php clone (new Bar())->prop;");
    smoke_test!(clone_paren_array_access_smoke, "<?php clone ($a)[0];");
    smoke_test!(clone_paren_static_const_smoke, "<?php clone ($a)::CONST;");

    test_expression!(equality_below_comparison_eq, "$a == $b > $c", "($a == ($b > $c))");
    test_expression!(equality_below_comparison_neq, "$a != $b < $c", "($a != ($b < $c))");
    test_expression!(equality_below_comparison_identical, "$a === $b <= $c", "($a === ($b <= $c))");
    test_expression!(equality_below_comparison_not_identical, "$a !== $b >= $c", "($a !== ($b >= $c))");
    test_expression!(spaceship_is_equality_tier, "$a <=> $b > $c", "($a <=> ($b > $c))");
    test_expression!(yield_binds_tighter_than_or, "yield \"a\" or $b", "((yield \"a\") or $b)");
    test_expression!(yield_binds_tighter_than_and, "yield \"a\" and $b", "((yield \"a\") and $b)");
    test_expression!(yield_binds_tighter_than_xor, "yield \"a\" xor $b", "((yield \"a\") xor $b)");
    test_expression!(yield_from_binds_tighter_than_or, "yield from $a or $b", "((yield from $a) or $b)");
    test_expression!(print_binds_tighter_than_or, "print \"a\" or $b", "((print \"a\") or $b)");
    test_expression!(print_binds_tighter_than_and, "print \"a\" and $b", "((print \"a\") and $b)");
    test_expression!(assign_yield_below_and, "$x = yield \"a\" and $b", "(($x = (yield \"a\")) and $b)");

    test_expression!(
        reference_assignment_operand_keeps_relational_precedence,
        "$a == $b =& $c > $d",
        "($a == (($b = (& $c)) > $d))"
    );
    smoke_test!(reference_assignment_comparison_chain, "<?php $a[] =& $a == $a =& $b > gc_collect_cycles();");

    // `?>` consumes one directly following newline, so nothing sits between the switch and its first case.
    smoke_test!(
        issue_2806_switch_colon_close_tag_newline,
        "<?php switch ($t): ?>\n<?php case 'a': ?>x<?php endswitch ?>"
    );
    smoke_test!(
        issue_2806_switch_colon_close_tag_crlf,
        "<?php switch ($t): ?>\r\n<?php case 'a': ?>x<?php endswitch ?>"
    );
    smoke_test!(issue_2806_switch_colon_close_tag_cr, "<?php switch ($t): ?>\r<?php case 'a': ?>x<?php endswitch ?>");
    smoke_test!(issue_2806_switch_brace_close_tag_newline, "<?php switch ($t) { ?>\n<?php case 'a': ?>x<?php } ?>");
    smoke_test!(issue_2806_switch_colon_close_tag_short_open_tag, "<?php switch ($t): ?>\n<? case 'a': endswitch;");
    parse_error_test!(
        issue_2806_switch_colon_close_tag_two_newlines,
        "<?php switch ($t): ?>\n\n<?php case 'a': ?>x<?php endswitch ?>"
    );
    parse_error_test!(
        issue_2806_switch_colon_close_tag_space_newline,
        "<?php switch ($t): ?> \n<?php case 'a': ?>x<?php endswitch ?>"
    );

    // Legacy `{}` offset access (removed in PHP 8.0) still parses so PHP 7 code can be read;
    // the semantics checker reports it for PHP 8.0 and later.
    smoke_test!(brace_offset_on_variable, "<?php echo $s{0};");
    smoke_test!(brace_offset_assignment, "<?php $s{0} = 'x';");
    smoke_test!(brace_offset_chained_with_brackets, "<?php echo $a->b{0}[1]{2};");
    smoke_test!(brace_offset_on_static_property, "<?php echo Foo::$bar{0};");
    smoke_test!(brace_offset_on_call, "<?php echo foo(){0};");
    smoke_test!(brace_offset_on_string_literal, "<?php echo 'abc'{0};");
    smoke_test!(brace_offset_on_parenthesized, "<?php echo ($a . $b){$i + 1};");
    smoke_test!(brace_offset_in_braced_interpolation, "<?php echo \"{$s{0}}\";");
    smoke_test!(brace_offset_in_condition, "<?php while ($s{0}) {} if ($s{0}) {}");
    smoke_test!(property_hook_after_string_default, "<?php class A { public string $x = 'abc' { get => 1; } }");
    smoke_test!(property_hook_after_constant_default, "<?php class A { public string $x = FOO { get => 1; } }");
    smoke_test!(
        promoted_property_hook_after_default,
        "<?php class A { public function __construct(public string $x = FOO { get => 1; }) {} }"
    );
    smoke_test!(
        property_hook_with_block_body_after_default,
        "<?php class A { public string $x = 'abc' { get { return $this->x; } } }"
    );
    smoke_test!(
        property_hook_with_attribute_and_modifier_after_default,
        "<?php class A { public string $x = 'abc' { #[A] final set(string $v) { $this->x = $v; } } }"
    );
    smoke_test!(
        property_hook_by_reference_after_default,
        "<?php class A { public array $x = [] { &get => $this->x; } }"
    );
    // PHP 7 accepts brace offsets in default values, including nested ones.
    smoke_test!(brace_offset_in_property_default, "<?php class C { public $x = \"abc\"{1}; }");
    smoke_test!(brace_offset_in_nested_property_default, "<?php class C { public $x = [\"abc\"{1}]; }");
    smoke_test!(brace_offset_in_parameter_default, "<?php function f($x = \"abc\"{2}) {}");
    parse_error_test!(brace_offset_requires_index, "<?php echo $s{};");
    parse_error_test!(brace_offset_on_integer_literal, "<?php echo 1{0};");
    // PHP 7 rejects brace offsets on constants and class constants.
    parse_error_test!(brace_offset_on_constant, "<?php echo FOO{0};");
    parse_error_test!(brace_offset_on_class_constant, "<?php echo K::B{1};");
}

mod semantics {
    use std::borrow::Cow;

    use mago_allocator::LocalArena;
    use mago_database::file::File;
    use mago_span::Position;
    use mago_span::Span;
    use mago_syntax::cst::*;
    use mago_syntax::error::ParseError;
    use mago_syntax::parser::parse_file;
    use mago_syntax::token::TokenKind;

    fn with_expression(code: &str, check: impl FnOnce(&Expression<'_>)) {
        let arena = LocalArena::new();
        let source = format!("<?php {code};");
        let file = File::ephemeral(Cow::Borrowed(b"semantics".as_slice()), Cow::Owned(source.into_bytes()));
        let program = parse_file(&arena, &file);

        assert!(program.errors.is_empty(), "`{code}` failed to parse: {:?}", program.errors);

        let Some(Statement::Expression(statement)) = program.statements.get(1) else {
            panic!("`{code}` did not produce an expression statement");
        };

        check(statement.expression);
    }

    fn with_interpolated_offset(code: &str, check: impl FnOnce(&Expression<'_>)) {
        with_expression(code, |expression| {
            let Expression::CompositeString(CompositeString::Interpolated(string)) = expression else {
                panic!("`{code}` is not an interpolated string: {expression:?}");
            };

            let access = string.parts.iter().find_map(|part| match part {
                StringPart::Expression(Expression::ArrayAccess(access)) => Some(access),
                _ => None,
            });

            let Some(access) = access else {
                panic!("`{code}` has no interpolated array access");
            };

            check(access.index);
        });
    }

    fn assert_string_key(expression: &Expression<'_>, expected: &[u8]) {
        let Expression::Identifier(Identifier::Local(identifier)) = expression else {
            panic!("expected a local identifier string key, got {expression:?}");
        };

        assert_eq!(identifier.value, expected, "string key bytes mismatch");
    }

    #[test]
    fn dollar_brace_bareword_outside_string_is_constant_access() {
        with_expression("${foo}", |expression| {
            let Expression::Variable(Variable::Indirect(indirect)) = expression else {
                panic!("expected an indirect variable, got {expression:?}");
            };

            assert!(
                matches!(indirect.expression, Expression::ConstantAccess(_)),
                "expected ConstantAccess inside `${{foo}}`, got {:?}",
                indirect.expression
            );
        });
    }

    #[test]
    fn dollar_brace_bareword_in_assignment_is_constant_access() {
        with_expression("$x = ${foo}", |expression| {
            let Expression::Assignment(assignment) = expression else {
                panic!("expected an assignment, got {expression:?}");
            };
            let Expression::Variable(Variable::Indirect(indirect)) = assignment.rhs else {
                panic!("expected an indirect variable on the rhs, got {:?}", assignment.rhs);
            };

            assert!(
                matches!(indirect.expression, Expression::ConstantAccess(_)),
                "expected ConstantAccess, got {:?}",
                indirect.expression
            );
        });
    }

    #[test]
    fn dollar_brace_bareword_inside_string_is_identifier() {
        with_expression(r#""${foo}""#, |expression| {
            let Expression::CompositeString(CompositeString::Interpolated(string)) = expression else {
                panic!("expected an interpolated string, got {expression:?}");
            };

            let indirect = string.parts.iter().find_map(|part| match part {
                StringPart::Expression(Expression::Variable(Variable::Indirect(indirect))) => Some(indirect),
                _ => None,
            });

            let Some(indirect) = indirect else {
                panic!("no indirect variable in `\"${{foo}}\"`");
            };

            assert!(
                matches!(indirect.expression, Expression::Identifier(_)),
                "expected Identifier inside string `${{foo}}`, got {:?}",
                indirect.expression
            );
        });
    }

    fn with_interpolated_indirect_variable(code: &str, check: impl FnOnce(&Expression<'_>)) {
        with_expression(code, |expression| {
            let Expression::CompositeString(CompositeString::Interpolated(string)) = expression else {
                panic!("`{code}` is not an interpolated string: {expression:?}");
            };

            let indirect = string.parts.iter().find_map(|part| match part {
                StringPart::Expression(Expression::Variable(Variable::Indirect(indirect))) => Some(indirect),
                _ => None,
            });

            let Some(indirect) = indirect else {
                panic!("`{code}` has no `${{...}}` indirect variable");
            };

            check(indirect.expression);
        });
    }

    #[test]
    fn dollar_brace_with_surrounding_whitespace_is_constant_access() {
        with_interpolated_indirect_variable(r#""${ foo }""#, |inner| {
            assert!(matches!(inner, Expression::ConstantAccess(_)), "expected ConstantAccess, got {inner:?}");
        });
    }

    #[test]
    fn dollar_brace_with_leading_whitespace_is_constant_access() {
        with_interpolated_indirect_variable(r#""${ foo}""#, |inner| {
            assert!(matches!(inner, Expression::ConstantAccess(_)), "expected ConstantAccess, got {inner:?}");
        });
    }

    #[test]
    fn dollar_brace_with_trailing_whitespace_is_constant_access() {
        with_interpolated_indirect_variable(r#""${foo }""#, |inner| {
            assert!(matches!(inner, Expression::ConstantAccess(_)), "expected ConstantAccess, got {inner:?}");
        });
    }

    #[test]
    fn brace_offset_is_array_access_spanning_the_braces() {
        with_expression("$s{1}{2}", |expression| {
            let Expression::ArrayAccess(outer) = expression else {
                panic!("expected an array access, got {expression:?}");
            };
            let Expression::ArrayAccess(inner) = outer.array else {
                panic!("expected a nested array access, got {:?}", outer.array);
            };

            assert!(matches!(inner.array, Expression::Variable(_)), "expected $s, got {:?}", inner.array);
            assert_eq!((inner.left_bracket.start.offset, inner.right_bracket.start.offset), (8, 10));
            assert_eq!((outer.left_bracket.start.offset, outer.right_bracket.start.offset), (11, 13));
        });
    }

    #[test]
    fn brace_after_simple_interpolation_is_literal_text() {
        with_expression(r#""$s{0}""#, |expression| {
            let Expression::CompositeString(string) = expression else {
                panic!("expected a composite string, got {expression:?}");
            };

            assert!(
                string.parts().iter().all(|part| !matches!(part, StringPart::Expression(Expression::ArrayAccess(_)))),
                "`{{0}}` after a simple interpolation must stay literal text: {string:?}"
            );
        });
    }

    #[test]
    fn dollar_brace_immediate_offset_form_is_identifier() {
        with_interpolated_indirect_variable(r#""${foo[0]}""#, |inner| {
            let Expression::ArrayAccess(access) = inner else {
                panic!("expected an array access, got {inner:?}");
            };

            assert!(
                matches!(access.array, Expression::Identifier(_)),
                "expected Identifier label, got {:?}",
                access.array
            );
        });
    }

    #[test]
    fn interpolated_offset_hex_is_string_key() {
        with_interpolated_offset(r#""$a[0x0]""#, |index| assert_string_key(index, b"0x0"));
    }

    #[test]
    fn interpolated_offset_binary_is_string_key() {
        with_interpolated_offset(r#""$a[0b1]""#, |index| assert_string_key(index, b"0b1"));
    }

    #[test]
    fn interpolated_offset_leading_zero_is_string_key() {
        with_interpolated_offset(r#""$a[00]""#, |index| assert_string_key(index, b"00"));
    }

    #[test]
    fn interpolated_offset_octal_like_is_string_key() {
        with_interpolated_offset(r#""$a[07]""#, |index| assert_string_key(index, b"07"));
    }

    #[test]
    fn interpolated_offset_negative_zero_is_string_key() {
        with_interpolated_offset(r#""$a[-0]""#, |index| assert_string_key(index, b"-0"));
    }

    #[test]
    fn interpolated_offset_negative_leading_zero_is_string_key() {
        with_interpolated_offset(r#""$a[-00]""#, |index| assert_string_key(index, b"-00"));
    }

    #[test]
    fn interpolated_offset_negative_hex_is_string_key() {
        with_interpolated_offset(r#""$a[-0x1]""#, |index| assert_string_key(index, b"-0x1"));
    }

    #[test]
    fn interpolated_offset_true_is_string_key() {
        with_interpolated_offset(r#""$a[true]""#, |index| assert_string_key(index, b"true"));
    }

    #[test]
    fn interpolated_offset_false_is_string_key() {
        with_interpolated_offset(r#""$a[false]""#, |index| assert_string_key(index, b"false"));
    }

    #[test]
    fn interpolated_offset_null_is_string_key() {
        with_interpolated_offset(r#""$a[null]""#, |index| assert_string_key(index, b"null"));
    }

    fn assert_parse_error(code: &str) {
        let arena = LocalArena::new();
        let source = format!("<?php {code};");
        let file = File::ephemeral(Cow::Borrowed(b"semantics".as_slice()), Cow::Owned(source.into_bytes()));
        let program = parse_file(&arena, &file);

        assert!(!program.errors.is_empty(), "`{code}` was expected to fail to parse but parsed cleanly");
    }

    #[test]
    fn interpolated_float_offset_is_a_parse_error() {
        assert_parse_error(r#""$a[1.5]""#);
    }

    #[test]
    fn interpolated_arithmetic_offset_is_a_parse_error() {
        assert_parse_error(r#""$a[1+2]""#);
    }

    fn parse_errors(code: &str, check: impl FnOnce(&[ParseError])) {
        let arena = LocalArena::new();
        let source = format!("<?php {code};");
        let file = File::ephemeral(Cow::Borrowed(b"semantics".as_slice()), Cow::Owned(source.into_bytes()));
        let program = parse_file(&arena, &file);

        check(program.errors);
    }

    #[test]
    fn block_after_missing_parenthesis_is_not_a_brace_offset() {
        for code in ["if ($a { foreach ($b as $c) { d(); } }", "if ($a { if ($b) { d(); } }", "while ($a { return; }"] {
            parse_errors(code, |errors| {
                assert_eq!(errors.len(), 1, "`{code}`: {errors:?}");
            });
        }
    }

    #[test]
    fn trait_body_after_constant_is_not_a_brace_offset() {
        // php-src traits/bug55524: `Base {` must leave the `{` unconsumed, not read the body as `Base{...}`.
        let code = "trait Foo extends Base { function f() { g(); } }";
        parse_errors(code, |errors| {
            assert!(
                matches!(errors.last(), Some(ParseError::UnexpectedToken(_, TokenKind::LeftBrace, span)) if span.start.offset == 29),
                "`{code}`: {errors:?}"
            );
        });
    }

    #[test]
    fn interpolated_offset_outside_the_grammar_is_one_parse_error() {
        for (code, kind, offset) in [
            (r#""$a['k']""#, TokenKind::LiteralString, 10),
            (r#""$a["k"]""#, TokenKind::LiteralString, 10),
            (r#""x $a['k'] y""#, TokenKind::LiteralString, 12),
            ("`$a['k']`", TokenKind::LiteralString, 10),
            ("<<<EOT\n$a['k']\nEOT", TokenKind::LiteralString, 16),
            (r#""$a[]""#, TokenKind::RightBracket, 10),
            (r#""$a[$b[0]]""#, TokenKind::LeftBracket, 12),
            (r#""$a[$b()]""#, TokenKind::LeftParenthesis, 12),
            (r#""$a[-$b]""#, TokenKind::Variable, 11),
            (r#""$a[$$b]""#, TokenKind::Dollar, 10),
            (r#""$a[-k]""#, TokenKind::OffsetString, 11),
        ] {
            parse_errors(code, |errors| {
                assert!(
                    matches!(errors, [ParseError::UnexpectedToken(_, found, span)] if *found == kind && span.start.offset == offset),
                    "`{code}`: {errors:?}"
                );
            });
        }
    }

    #[test]
    fn interpolated_offset_inside_the_grammar_has_no_parse_error() {
        for code in [
            r#""$a[k] $a[0] $a[-1] $a[0x1] $a[$b]""#,
            r#""$a[k]['l'] $a->b['k'] $a[k](1)""#,
            r#""{$a['k']} ${a['k']} ${$a['k']}""#,
            r#""$a[$b]$c""#,
            r#""$a $b" . $c['k']"#,
            "<<<EOT\n$a[$b] $a[k]\nEOT",
            "`$a[$b] $a[k]`",
        ] {
            parse_errors(code, |errors| assert!(errors.is_empty(), "`{code}`: {errors:?}"));
        }
    }

    #[test]
    fn interpolated_offset_bareword_is_string_key() {
        with_interpolated_offset(r#""$a[bar]""#, |index| assert_string_key(index, b"bar"));
    }

    #[test]
    fn interpolated_offset_canonical_integer_stays_integer() {
        with_interpolated_offset(r#""$a[5]""#, |index| {
            let Expression::Literal(Literal::Integer(integer)) = index else {
                panic!("expected an integer literal, got {index:?}");
            };

            assert_eq!(integer.raw, b"5");
        });
    }

    #[test]
    fn interpolated_offset_zero_stays_integer() {
        with_interpolated_offset(r#""$a[0]""#, |index| {
            assert!(matches!(index, Expression::Literal(Literal::Integer(_))), "expected integer, got {index:?}");
        });
    }

    #[test]
    fn interpolated_offset_canonical_negative_stays_numeric() {
        with_interpolated_offset(r#""$a[-5]""#, |index| {
            let Expression::UnaryPrefix(unary) = index else {
                panic!("expected a unary prefix, got {index:?}");
            };

            assert!(
                matches!(unary.operator, UnaryPrefixOperator::Negation(_)),
                "expected negation, got {:?}",
                unary.operator
            );
            assert!(
                matches!(unary.operand, Expression::Literal(Literal::Integer(_))),
                "expected integer operand, got {:?}",
                unary.operand
            );
        });
    }

    #[test]
    fn interpolated_offset_variable_is_untouched() {
        with_interpolated_offset(r#""$a[$b]""#, |index| {
            assert!(matches!(index, Expression::Variable(_)), "expected a variable, got {index:?}");
        });
    }

    #[test]
    fn interpolated_offset_i64_min_stays_a_uniform_negation() {
        with_interpolated_offset(r#""$a[-9223372036854775808]""#, |index| {
            let Expression::UnaryPrefix(unary) = index else {
                panic!("expected a unary prefix, got {index:?}");
            };

            assert!(matches!(unary.operator, UnaryPrefixOperator::Negation(_)), "expected negation");
            assert!(
                matches!(unary.operand, Expression::Literal(Literal::Integer(integer)) if integer.value == Some(1u64 << 63)),
                "expected the magnitude 2^63, got {:?}",
                unary.operand
            );
        });
    }

    #[test]
    fn interpolated_offset_below_i64_min_is_a_string_key() {
        with_interpolated_offset(r#""$a[-9223372036854775809]""#, |index| {
            assert_string_key(index, b"-9223372036854775809");
        });
    }

    fn with_document_string(code: &str, check: impl FnOnce(&DocumentString<'_>)) {
        let arena = LocalArena::new();
        let file = File::ephemeral(Cow::Borrowed(b"semantics".as_slice()), Cow::Owned(code.as_bytes().to_vec()));
        let program = parse_file(&arena, &file);

        assert!(program.errors.is_empty(), "`{code}` failed to parse: {:?}", program.errors);

        let document = program.statements.iter().find_map(|statement| match statement {
            Statement::Expression(statement) => match statement.expression {
                Expression::Assignment(assignment) => match assignment.rhs {
                    Expression::CompositeString(CompositeString::Document(document)) => Some(document),
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        });

        let Some(document) = document else {
            panic!("`{code}` has no heredoc/nowdoc assignment");
        };

        check(document);
    }

    #[test]
    fn nested_same_name_heredoc_measures_outer_indentation() {
        let code = "<?php\n$y = <<<DOC\n        b\n        ${<<<DOC\n            a\n            DOC}\n         d\n        DOC;\n";

        with_document_string(code, |document| {
            assert!(
                matches!(document.indentation, DocumentIndentation::Whitespace(8)),
                "expected 8-space indentation, got {:?}",
                document.indentation
            );

            let last_literal = document.parts.iter().rev().find_map(|part| match part {
                StringPart::Literal(literal) => Some(literal),
                _ => None,
            });

            assert_eq!(
                last_literal.and_then(|literal| literal.value),
                Some(b" d".as_slice()),
                "the ` d` line should keep one leading space"
            );
        });
    }

    #[test]
    fn issue_2806_switch_tag_pair_preserves_newline_span() {
        let colon = "<?php switch ($t): ?>";
        let brace = "<?php switch ($t) { ?>";
        let endswitch = "<?php case 'a': ?>x<?php endswitch ?>";

        for (prefix, newline, suffix) in [
            (colon, "\n", endswitch),
            (colon, "\r\n", endswitch),
            (colon, "\r", endswitch),
            (colon, "\n", "<? case 'a': endswitch;"),
            (brace, "\n", "<?php case 'a': ?>x<?php } ?>"),
            (colon, "", endswitch),
        ] {
            let arena = LocalArena::new();
            let code = format!("{prefix}{newline}{suffix}");
            let file = File::ephemeral(Cow::Borrowed(b"issue_2806".as_slice()), Cow::Owned(code.into_bytes()));
            let program = parse_file(&arena, &file);

            assert!(program.errors.is_empty(), "failed to parse with separator {newline:?}: {:?}", program.errors);

            let Some(Statement::Switch(switch)) = program.statements.get(1) else {
                panic!("expected a switch statement, got {:?}", program.statements.get(1));
            };
            let terminator = match &switch.body {
                SwitchBody::ColonDelimited(body) => body.optional_terminator,
                SwitchBody::BraceDelimited(body) => body.optional_terminator,
            };
            let Some(Terminator::TagPair(_, separator, _)) = terminator else {
                panic!("expected a tag pair terminator, got {terminator:?}");
            };

            let expected = (!newline.is_empty()).then(|| {
                Span::new(
                    file.id,
                    Position::new(prefix.len() as u32),
                    Position::new((prefix.len() + newline.len()) as u32),
                )
            });
            assert_eq!(separator, expected, "incorrect span for separator {newline:?}");
        }
    }

    #[test]
    #[cfg_attr(miri, ignore)]
    fn deep_access_chain_span_does_not_recurse() {
        use mago_span::HasSpan;

        let arena = LocalArena::new();
        let code = format!("<?php $x{}->p[0];", "->foo()".repeat(100_000));
        let file = File::ephemeral(Cow::Borrowed(b"deep_chain".as_slice()), Cow::Owned(code.into_bytes()));
        let program = parse_file(&arena, &file);

        assert!(program.errors.is_empty(), "{:?}", program.errors);
        assert_eq!(program.statements.get(1).map(|statement| statement.span().start.offset), Some(6));
    }

    #[test]
    #[cfg_attr(miri, ignore)]
    fn deep_type_hints_and_nested_variables_stop_at_the_recursion_limit() {
        let spawned = std::thread::Builder::new().stack_size(128 * 1024 * 1024).spawn(|| {
            for code in [
                format!("<?php function f({}int{} $x) {{}}", "(".repeat(100_000), ")".repeat(100_000)),
                format!("<?php function f({}int $x) {{}}", "?".repeat(100_000)),
                format!("<?php echo {}x;", "$".repeat(100_000)),
            ] {
                let arena = LocalArena::new();
                let file = File::ephemeral(Cow::Borrowed(b"deep_nesting".as_slice()), Cow::Owned(code.into_bytes()));
                let program = parse_file(&arena, &file);

                assert!(
                    program.errors.iter().any(|error| matches!(error, ParseError::RecursionLimitExceeded(_))),
                    "{:?}",
                    program.errors
                );
            }
        });

        assert!(spawned.expect("failed to spawn parser thread").join().is_ok(), "parser thread failed");
    }
}
