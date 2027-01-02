<?php

declare(strict_types=1);

abstract class LiteralClassNameBase {}

final class LiteralClassNameChild extends LiteralClassNameBase {}

final class LiteralClassNameOther {}

/** @param class-string<LiteralClassNameBase> $name */
function literal_class_name_of_type(string $name): int
{
    if ($name === 'LiteralClassNameChild') {
        return strlen($name);
    }

    return 0;
}

/**
 * @template T of LiteralClassNameBase
 *
 * @param class-string<T> $name
 */
function literal_class_name_of_template(string $name): int
{
    return match ($name) {
        'LiteralClassNameChild' => strlen($name),
        default => 0,
    };
}

/** @param class-string $name */
function literal_class_name_of_any(string $name): int
{
    if ($name === 'LiteralClassNameOther' || $name === 'NotAKnownClass') {
        return strlen($name);
    }

    return 0;
}

function literal_class_name_of_literal(): int
{
    $name = LiteralClassNameChild::class;
    // @mago-expect analysis:redundant-comparison,redundant-condition
    if ($name === 'LiteralClassNameChild') {
        return 1;
    }

    return 0;
}
