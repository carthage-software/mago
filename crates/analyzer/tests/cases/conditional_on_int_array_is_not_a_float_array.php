<?php

declare(strict_types=1);

function conditional_float_array_takes_int(int $_x): void {}

/**
 * @template T of array<int|float>
 *
 * @param T $a
 *
 * @return (T is array<float> ? float : int)
 */
function conditional_float_array_total(array $a): int|float
{
    return (int) array_sum($a);
}

/**
 * @template T of array{a: int|float}
 *
 * @param T $a
 *
 * @return (T is array{a: float} ? float : int)
 */
function conditional_float_array_shaped(array $a): int|float
{
    return (int) $a['a'];
}

/**
 * @param non-empty-list<int> $ints
 * @param array{a: int} $shape
 * @param list<float> $floats
 * @param list<int> $maybe_empty
 */
function conditional_float_array_callers(array $ints, array $shape, array $floats, array $maybe_empty): float
{
    conditional_float_array_takes_int(conditional_float_array_total($ints));
    conditional_float_array_takes_int(conditional_float_array_total($shape));
    conditional_float_array_takes_int(conditional_float_array_shaped($shape));

    // @mago-expect analysis:possibly-invalid-argument
    conditional_float_array_takes_int(conditional_float_array_total($maybe_empty));

    return conditional_float_array_total($floats);
}
