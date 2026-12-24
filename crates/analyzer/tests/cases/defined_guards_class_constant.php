<?php

declare(strict_types=1);

final class DefinedGuardedConstants
{
    public const EXISTING = 1;
}

function defined_guard_take(mixed $_value): void
{
}

/**
 * @param class-string<DefinedGuardedConstants> $class
 */
function defined_guards_class_constant(string $class): void
{
    if (defined($class . '::OPTIONAL')) {
        defined_guard_take($class::OPTIONAL);
    }

    if (defined('DefinedGuardedConstants::LATER')) {
        defined_guard_take(DefinedGuardedConstants::LATER);
    }

    // @mago-expect analysis:non-existent-class-constant,no-value
    defined_guard_take(DefinedGuardedConstants::MISSING);
}
