use mago_allocator::Arena;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::string::TString;
use mago_codex::ttype::atomic::scalar::string::TStringCasing;
use mago_codex::ttype::atomic::scalar::string::TStringLiteral;
use mago_codex::ttype::get_literal_string;
use mago_codex::ttype::get_never;
use mago_codex::ttype::get_non_empty_string;
use mago_codex::ttype::get_non_empty_unspecified_literal_string;
use mago_codex::ttype::get_string;
use mago_codex::ttype::get_truthy_string;
use mago_codex::ttype::get_unspecified_literal_string;
use mago_codex::ttype::union::TUnion;
use mago_span::HasSpan;
use mago_syntax::cst::CompositeString;
use mago_syntax::cst::StringPart;
use mago_word::Word;
use mago_word::word;

use crate::analyzable::Analyzable;
use crate::artifacts::AnalysisArtifacts;
use crate::common::construct::report_impure_construct;
use crate::context::Context;
use crate::context::block::BlockContext;
use crate::error::AnalysisError;
use crate::expression::binary::concat::has_non_decimal_text;
use crate::expression::binary::concat::mark_non_decimal;
use crate::expression::unary::cast_type_to_string;
use crate::utils::expression::get_block_expression_id;

impl<'ast, 'arena> Analyzable<'ast, 'arena> for CompositeString<'arena> {
    fn analyze<'ctx, A>(
        &'ast self,
        context: &mut Context<'ctx, 'arena, A>,
        block_context: &mut BlockContext<'ctx>,
        artifacts: &mut AnalysisArtifacts,
    ) -> Result<(), AnalysisError>
    where
        A: Arena,
    {
        analyze_parts(self, context, block_context, artifacts)?;

        if let CompositeString::ShellExecute(shell_execute) = self {
            if block_context.scope.is_pure() {
                report_impure_construct(context, "shell execution", shell_execute.span());
            }

            let mut result_type = get_string();
            result_type.types.to_mut().extend([TAtomic::Scalar(TScalar::r#false()), TAtomic::Null]);
            artifacts.set_expression_type(self, result_type);
        }

        Ok(())
    }
}

fn analyze_parts<'ctx, 'arena, A>(
    string: &CompositeString<'arena>,
    context: &mut Context<'ctx, 'arena, A>,
    block_context: &mut BlockContext<'ctx>,
    artifacts: &mut AnalysisArtifacts,
) -> Result<(), AnalysisError>
where
    A: Arena,
{
    let mut non_empty = false;
    let mut truthy = false;
    let mut all_literals = true;
    let mut lowercase = true;
    let mut uppercase = true;
    let mut resulting_strings: Option<Vec<String>> = Some(vec![String::new()]);
    let mut impossible = false;
    let mut is_non_decimal = false;

    for part in string.parts().as_slice() {
        let (part_type, part_expression_id) = match part {
            StringPart::Literal(literal_string_part) => {
                let literal = literal_string_part.value.unwrap_or(literal_string_part.raw);
                truthy = truthy || (!literal.is_empty() && (non_empty || literal != b"0"));
                non_empty = non_empty || !literal.is_empty();
                lowercase = lowercase && !literal.iter().any(u8::is_ascii_uppercase);
                uppercase = uppercase && !literal.iter().any(u8::is_ascii_lowercase);
                is_non_decimal = is_non_decimal || literal_string_part.value.is_some_and(has_non_decimal_text);
                if let Some(strings) = resulting_strings.as_mut() {
                    if let Some(Ok(part_str)) = literal_string_part.value.map(str::from_utf8) {
                        for s in strings.iter_mut() {
                            s.push_str(part_str);
                        }
                    } else {
                        resulting_strings = None;
                    }
                }

                continue;
            }
            StringPart::Expression(expression) => {
                let was_inside_general_use = block_context.flags.inside_general_use();
                block_context.flags.set_inside_general_use(true);
                expression.analyze(context, block_context, artifacts)?;
                block_context.flags.set_inside_general_use(was_inside_general_use);

                (
                    artifacts.get_rc_expression_type(expression).cloned(),
                    get_block_expression_id(expression, context, block_context),
                )
            }
            StringPart::BracedExpression(braced_expression) => {
                let was_inside_general_use = block_context.flags.inside_general_use();
                block_context.flags.set_inside_general_use(true);
                braced_expression.expression.analyze(context, block_context, artifacts)?;
                block_context.flags.set_inside_general_use(was_inside_general_use);

                (
                    artifacts.get_rc_expression_type(&braced_expression.expression).cloned(),
                    get_block_expression_id(braced_expression.expression, context, block_context),
                )
            }
        };

        let Some(part_type) = part_type else {
            all_literals = false;
            resulting_strings = None;

            // TODO: maybe it is worth reporting an issue here?
            continue;
        };

        let casted_part_type = cast_type_to_string(
            &part_type,
            part_expression_id.as_ref().map(|w| w.as_bytes()),
            context,
            block_context,
            artifacts,
            part.span(),
        )?;

        if casted_part_type.is_never() {
            impossible = true;

            continue;
        }

        if string
            .parts()
            .iter()
            .filter(
                |part| !matches!(part, StringPart::Literal(literal) if literal.value.unwrap_or(literal.raw).is_empty()),
            )
            .count()
            == 1
        {
            artifacts.set_expression_type(string, casted_part_type);

            return Ok(());
        }

        let part_is_int = part_type.is_int();
        let mut is_non_empty_part = true;
        let mut is_truthy_part = true;
        let mut part_is_all_literals = true;
        let mut has_unspecified_literal = false;
        let mut part_literal_values: Vec<Word> = Vec::new();

        for cast_part_atomic in casted_part_type.types.as_ref() {
            is_non_empty_part = is_non_empty_part && cast_part_atomic.is_non_empty_string();
            is_truthy_part = is_truthy_part && cast_part_atomic.is_truthy();
            if !part_is_int {
                lowercase = lowercase
                    && matches!(cast_part_atomic, TAtomic::Scalar(TScalar::String(string)) if string.is_lowercase());
                uppercase = uppercase
                    && matches!(cast_part_atomic, TAtomic::Scalar(TScalar::String(string)) if string.is_uppercase());
            }

            if !part_is_all_literals {
                continue;
            }

            let TAtomic::Scalar(TScalar::String(TString { literal: Some(literal), .. })) = cast_part_atomic else {
                part_is_all_literals = false;

                continue;
            };

            match literal {
                TStringLiteral::Unspecified => {
                    has_unspecified_literal = true;
                }
                TStringLiteral::Value(literal_string) => {
                    if !part_literal_values.contains(literal_string) {
                        part_literal_values.push(*literal_string);
                    }
                }
            }
        }

        truthy = truthy || is_truthy_part || (non_empty && is_non_empty_part);
        non_empty = non_empty || is_non_empty_part;
        all_literals = all_literals && part_is_all_literals;
        is_non_decimal = is_non_decimal
            || part_is_all_literals
                && !has_unspecified_literal
                && part_literal_values.iter().all(|value| has_non_decimal_text(value.as_bytes()));

        if !part_is_all_literals || has_unspecified_literal {
            resulting_strings = None;
        } else if let Some(strings) = resulting_strings.as_mut() {
            if part_literal_values.len() == 1 {
                if let Ok(part_str) = std::str::from_utf8(part_literal_values[0].as_bytes()) {
                    for s in strings.iter_mut() {
                        s.push_str(part_str);
                    }
                } else {
                    resulting_strings = None;
                }
            } else {
                let mut new_strings = Vec::with_capacity(strings.len() * part_literal_values.len());
                let mut had_invalid = false;
                for s in strings.iter() {
                    for val in &part_literal_values {
                        if let Ok(part_str) = std::str::from_utf8(val.as_bytes()) {
                            let mut fork = s.clone();
                            fork.push_str(part_str);
                            new_strings.push(fork);
                        } else {
                            had_invalid = true;
                        }
                    }
                }

                if had_invalid {
                    resulting_strings = None;
                } else {
                    *strings = new_strings;
                }
            }
        }

        if resulting_strings.as_ref().is_some_and(|s| s.len() > context.settings.string_combination_threshold as usize)
        {
            resulting_strings = None;
        }
    }

    let mut resulting_type = if impossible {
        get_never()
    } else if let Some(literal_strings) = resulting_strings {
        if literal_strings.len() == 1 {
            get_literal_string(word(literal_strings[0].as_bytes()))
        } else {
            TUnion::from_vec(
                literal_strings.iter().map(|s| TAtomic::Scalar(TScalar::literal_string(word(s.as_bytes())))).collect(),
            )
        }
    } else if lowercase || uppercase {
        let casing = if lowercase { TStringCasing::Lowercase } else { TStringCasing::Uppercase };
        let non_empty = truthy || non_empty;
        TUnion::from_atomic(TAtomic::Scalar(TScalar::String(if all_literals {
            TString::unspecified_literal_with_props(false, truthy, non_empty, false, casing)
        } else {
            TString::general_with_props(false, truthy, non_empty, false, casing)
        })))
    } else if truthy {
        if all_literals {
            TUnion::from_atomic(TAtomic::Scalar(TScalar::String(TString::unspecified_literal_with_props(
                false,
                true,
                true,
                false,
                TStringCasing::Unspecified,
            ))))
        } else {
            get_truthy_string()
        }
    } else if non_empty {
        if all_literals { get_non_empty_unspecified_literal_string() } else { get_non_empty_string() }
    } else if all_literals {
        get_unspecified_literal_string()
    } else {
        get_string()
    };

    if is_non_decimal {
        mark_non_decimal(&mut resulting_type);
    }

    artifacts.set_expression_type(string, resulting_type);

    Ok(())
}

#[cfg(test)]
mod tests {
    use indoc::indoc;

    use crate::code::IssueCode;
    use crate::test_analysis;

    test_analysis! {
        name = correctly_identifies_non_empty_string_from_expression,
        code = indoc! {r#"
            <?php

            /**
             * @param non-empty-string $x
             * @return non-empty-string
             */
            function x(string $x): string
            {
                return "$x";
            }
        "#}
    }

    test_analysis! {
        name = correctly_identifies_literal_strings_from_expression,
        code = indoc! {r#"
            <?php

            /**
             * @param 'X' $x
             * @param 'Y' $y
             * @return 'Hello, X and Y!'
             */
            function hello(string $x, string $y): string
            {
                return "Hello, $x and $y!";
            }
        "#}
    }

    test_analysis! {
        name = composite_string_all_literal_parts_non_empty,
        code = indoc! {r#"
            <?php

            /** @return "Hello world!" */
            function get_greeting(): string {
                $name = "world";
                return "Hello $name!";
            }
        "#}
    }

    test_analysis! {
        name = composite_string_all_literal_parts_can_be_empty,
        code = indoc! {r#"
            <?php
            /**
             * @param ""|literal-string $name
             * @return literal-string
             */
            function get_greeting_optional_name(string $name): string {
                return "Hello $name";
            }

            /**
             * @param ""|"user" $name_part
             * @return non-empty-literal-string
             */
            function get_prefix_maybe(string $name_part, bool $flag): string {
                 $prefix = "";
                 if ($flag) {
                    $prefix = "prefix";
                }

                return "$prefix-$name_part";
            }

            /**
             * @param ""|"A" $p1
             * @param ""|"B" $p2
             * @return literal-string
             */
            function combine_optional_parts(string $p1, string $p2): string {
                return "$p1$p2";
            }
        "#}
    }

    test_analysis! {
        name = composite_string_part_type_unknown,
        code = indoc! {r#"
            <?php

            /** @return non-empty-string */
            function get_string_with_unknown_part(): string {
                return "Value: $undefinedVar";
            }
        "#},
        issues = [
            IssueCode::UndefinedVariable,
        ]
    }

    test_analysis! {
        name = composite_string_array_to_string,
        code = indoc! {r#"
            <?php

            /** @return 'Array: Array' */
            function get_string_with_array(): string {
                $arr = [1, 2];
                return "Array: $arr";
            }
        "#},
        issues = [
            IssueCode::ArrayToStringConversion,
        ]
    }

    test_analysis! {
        name = composite_string_object_no_to_string,
        code = indoc! {r#"
            <?php

            class MySimpleClass {}

            /** @return non-empty-string */
            function get_string_with_object(MySimpleClass $obj): string {
                return "Object: $obj";
            }
        "#},
        issues = [
            IssueCode::InvalidTypeCast,
        ]
    }

    test_analysis! {
        name = composite_string_null_interpolated,
        code = indoc! {r#"
            <?php

            /** @return 'Value: ' (literal) */
            function get_string_with_null(): string {
                $val = null;
                return "Value: $val";
            }
        "#},
    }

    test_analysis! {
        name = composite_string_bools_interpolated,
        code = indoc! {r#"
            <?php

            /** @return 'T:1 F:' (literal) */
            function get_string_with_bools(): string {
                $t = true;
                $f = false;

                return "T:$t F:$f";
            }
        "#},
    }

    test_analysis! {
        name = composite_string_all_empty_literals,
        code = indoc! {r#"
            <?php

            /** @return "" (literal) */
            function get_empty_string_from_parts(): string {
                $a = "";
                $b = "";
                return "$a$b";
            }
        "#}
    }

    test_analysis! {
        name = composite_string_literal_and_general_string_non_empty,
        code = indoc! {r#"
            <?php

            /**
             * @param string $name
             * @return non-empty-string
             */
            function greet(string $name): string {
                return "Hello $name!";
            }
        "#}
    }

    test_analysis! {
        name = composite_string_literal_and_non_empty_string,
        code = indoc! {r#"
            <?php

            /**
             * @param non-empty-string $name
             * @return non-empty-string
             */
            function greet_strong(string $name): string {
                return "User: $name";
            }
        "#}
    }

    test_analysis! {
        name = composite_string_dynamic_could_be_empty,
        code = indoc! {r#"
            <?php
            /**
             * @param string $middlePart
             * @return string
             */
            function frame_string(string $middlePart): string {
                return "$middlePart";
            }
        "#},
    }

    test_analysis! {
        name = composite_string_literal_zero_string,
        code = indoc! {r#"
            <?php

            /** @return 'Count: 0' */
            function get_count_zero_string(): string {
                $countStr = "0";
                return "Count: $countStr";
            }
        "#},
    }

    test_analysis! {
        name = composite_string_int_interpolated,
        code = indoc! {r#"
            <?php

            /** @return 'Age: 25' */
            function describe_age(): string {
                $age = 25;
                return "Age: $age";
            }
        "#},
    }

    test_analysis! {
        name = composite_string_float_interpolated,
        code = indoc! {r#"
            <?php

            /** @return 'Price: 10.99' */
            function describe_price(): string {
                $price = 10.99;
                return "Price: $price";
            }
        "#},
    }

    test_analysis! {
        name = composite_string_all_unspecified_non_empty_literals,
        code = indoc! {r#"
            <?php

            /**
             * @param literal-string $s1
             * @param literal-string $s2
             * @return non-empty-literal-string
             */
            function combine_literals(string $s1, string $s2): string {
                return "$s1-$s2";
            }
        "#}
    }

    test_analysis! {
        name = composite_string_union_of_different_literals,
        code = indoc! {r#"
            <?php

            /**
             * @param 'red'|'v' $c
             * @return 'hist8_red'|'hist8_v'
             */
            function build_key(string $c): string {
                return "hist8_{$c}";
            }
        "#}
    }
}
