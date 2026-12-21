<?php

declare(strict_types=1);

final class ExcludedFinalClass
{
}

final class ExcludedOtherClass
{
}

class ExcludedOpenClass
{
}

enum ExcludedEnum
{
    case Only;
}

/**
 * @param class-string<ExcludedOtherClass> $_class
 */
function excluded_take_other(string $_class): void
{
}

/**
 * @param class-string<ExcludedOpenClass> $_class
 */
function excluded_take_open(string $_class): void
{
}

/**
 * @param class-string<ExcludedFinalClass>|class-string<ExcludedOtherClass> $final
 * @param class-string<ExcludedEnum>|class-string<ExcludedOtherClass> $enum
 * @param class-string<ExcludedOpenClass> $open
 */
function class_string_of_final_class_excludes_its_name(string $final, string $enum, string $open): void
{
    if ($final !== ExcludedFinalClass::class) {
        excluded_take_other($final);
    }

    if ($enum !== ExcludedEnum::class) {
        excluded_take_other($enum);
    }

    if ($open !== ExcludedOpenClass::class) {
        excluded_take_open($open);
    }
}
