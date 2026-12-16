<?php

declare(strict_types=1);

function bound_mixed(): mixed
{
    return 1;
}

/**
 * @template T
 * @template U of T
 *
 * @param T $a
 * @param U $b
 *
 * @return U
 */
function bound_second(mixed $a, mixed $b): mixed
{
    return $b;
}

/**
 * @template T
 * @template U of T
 * @template V of U
 *
 * @param T $a
 * @param U $b
 * @param V $c
 *
 * @return V
 */
function bound_chained(mixed $a, mixed $b, mixed $c): mixed
{
    return $c;
}

function bound_takes_int(int $value): void
{
    echo $value;
}

function bound_calls(): void
{
    // @mago-expect analysis:mixed-argument
    bound_takes_int(bound_second(bound_mixed(), bound_mixed()));
    // @mago-expect analysis:mixed-argument
    bound_takes_int(bound_chained(bound_mixed(), bound_mixed(), bound_mixed()));
}
