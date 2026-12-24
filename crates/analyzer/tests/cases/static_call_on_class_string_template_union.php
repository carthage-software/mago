<?php

declare(strict_types=1);

final class StaticCallTemplateInts
{
    public static function get(int $value): int
    {
        return $value;
    }
}

final class StaticCallTemplateStrings
{
    public static function get(int $value): string
    {
        return (string) $value;
    }
}

function static_call_template_take_int(int $value): void
{
    echo $value;
}

function static_call_template_take_string(string $value): void
{
    echo $value;
}

/**
 * @template U of class-string<StaticCallTemplateInts>|class-string<StaticCallTemplateStrings>
 * @template V of StaticCallTemplateInts::class|StaticCallTemplateStrings::class
 *
 * @param U $two
 * @param V $literal
 */
function static_call_on_class_string_template_union(string $two, string $literal): void
{
    // @mago-expect analysis:possibly-invalid-argument
    static_call_template_take_string($two::get(1));
    // @mago-expect analysis:possibly-invalid-argument
    static_call_template_take_int($literal::get(1));
}
