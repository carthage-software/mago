<?php

declare(strict_types=1);

/**
 * @template T
 *
 * @param T|non-empty-array<T> $value
 * @param T ...$values
 *
 * @return T
 */
function generic_first(mixed $value, mixed ...$values): mixed
{
    return array_first($values) ?? die(gettype($value));
}

/**
 * @template T
 *
 * @param T $first
 * @param T $second
 *
 * @return T
 */
function generic_either(mixed $first, mixed $second): mixed
{
    return $first ?? $second;
}

/** @param callable(null, int): (int|null) $_callback */
function takes_null_and_int(callable $_callback): void {}

/** @param callable(int, int, string): (int|string) $_callback */
function takes_three_values(callable $_callback): void {}

/** @param callable(list{string, string}): list<string> $_callback */
function takes_a_pair(callable $_callback): void {}

/** @param callable(null, int): int $_callback */
function wants_an_int(callable $_callback): void {}

/**
 * @template V
 * @template U
 *
 * @param callable(V, V): U $callback
 * @param V $value
 *
 * @return list{V, U}
 */
function generic_apply(callable $callback, mixed $value): array
{
    return [$value, $callback($value, $value)];
}

/**
 * @template V
 * @template W
 * @template U
 *
 * @param callable(V, W): U $callback
 * @param V $first
 * @param W $second
 *
 * @return U
 */
function generic_combine(callable $callback, mixed $first, mixed $second): mixed
{
    return $callback($first, $second);
}

takes_null_and_int(max(...));
takes_null_and_int(generic_first(...));
takes_null_and_int(generic_either(...));
takes_three_values(max(...));
takes_three_values(generic_first(...));
takes_a_pair(array_values(...));

// @mago-expect analysis:invalid-argument
wants_an_int(generic_first(...));
// @mago-expect analysis:invalid-argument
wants_an_int(generic_either(...));

\Mago\confirm(generic_apply(max(...), 5), 'list{int(5), int(5)}');
\Mago\confirm(generic_apply(generic_either(...), 'a'), "list{string('a'), string('a')}");
\Mago\confirm(generic_combine(max(...), 1, 'a'), "int(1)|string('a')");
\Mago\confirm(generic_combine(array_merge(...), [1], ['a']), "array<non-negative-int, int(1)|string('a')>");
\Mago\confirm(generic_combine('generic_either', null, 'a'), "null|string('a')");
