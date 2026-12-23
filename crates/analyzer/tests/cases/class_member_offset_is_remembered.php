<?php

declare(strict_types=1);

final class ClassMemberOffset
{
    public const string COMPUTED = 'k' . PHP_OS;

    public static string $key = 'k';
}

/**
 * @param array<string, ?string> $values
 */
function static_property_offset_is_remembered(array $values): int
{
    if (!isset($values[ClassMemberOffset::$key])) {
        $values[ClassMemberOffset::$key] = 'x';
    }

    return strlen($values[ClassMemberOffset::$key]);
}

/**
 * @param array<string, ?string> $values
 */
function computed_constant_offset_is_remembered(array $values): int
{
    if (!isset($values[ClassMemberOffset::COMPUTED])) {
        $values[ClassMemberOffset::COMPUTED] = 'x';
    }

    return strlen($values[ClassMemberOffset::COMPUTED]);
}

/**
 * @param array<string, ?string> $values
 */
function static_property_offset_is_forgotten_when_the_property_changes(array $values): int
{
    if (isset($values[ClassMemberOffset::$key])) {
        ClassMemberOffset::$key = 'other';

        // @mago-expect analysis:possibly-null-argument
        return strlen($values[ClassMemberOffset::$key]);
    }

    return 0;
}
