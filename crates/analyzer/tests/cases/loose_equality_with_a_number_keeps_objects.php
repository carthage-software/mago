<?php

declare(strict_types=1);

final class LooseEqualityPlain
{
    public function value(): int
    {
        return 1;
    }
}

function loose_equality_with_one_keeps_objects(int|LooseEqualityPlain $value): int
{
    if ($value == 1) {
        if ($value instanceof LooseEqualityPlain) {
            return $value->value();
        }
    }

    return 0;
}

function loose_equality_with_one_keeps_callables(int|callable $value): void
{
    if ($value == 1 && is_callable($value)) {
        $value();
    }
}

function loose_equality_with_one_float_keeps_objects(float|LooseEqualityPlain $value): string
{
    if ($value == 1.0) {
        return $value instanceof LooseEqualityPlain ? 'object' : 'float';
    }

    return 'other';
}

/**
 * @param resource|int $value
 */
function loose_equality_with_an_id_keeps_resources(mixed $value): string
{
    if ($value == 3) {
        return is_resource($value) ? 'resource' : 'int';
    }

    return 'other';
}

function loose_equality_with_a_number_keeps_gmp(int|GMP $value): string
{
    if ($value == 5) {
        return $value instanceof GMP ? 'gmp' : 'int';
    }

    return 'other';
}

function loose_equality_with_five_drops_plain_objects(int|LooseEqualityPlain $value): int
{
    if ($value == 5) {
        // @mago-expect analysis:impossible-condition
        if ($value instanceof LooseEqualityPlain) {
            return 2;
        }
    }

    return 0;
}
