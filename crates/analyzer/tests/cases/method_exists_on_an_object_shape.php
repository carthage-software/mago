<?php

declare(strict_types=1);

/** @param object{id: int} $value */
function takes_shape(object $value): int
{
    return $value->id;
}

/** @psalm-assert object{id: int} $value */
function assert_shape(object $value): void
{
    assert(isset($value->id) && is_int($value->id));
}

/** @param object{id: int} $value */
function shape_then_method(object $value): int
{
    if (method_exists($value, 'save')) {
        $value->save();

        return takes_shape($value) + $value->id;
    }

    return $value->id;
}

/** @param object{id: int}|null $value */
function after_the_check(?object $value): ?int
{
    if ($value !== null && method_exists($value, 'save')) {
        $value->save();
    }

    return $value?->id;
}

function method_then_shape(object $value): int
{
    if (method_exists($value, 'save')) {
        assert_shape($value);
        $value->save();

        return $value->id;
    }

    return 0;
}
