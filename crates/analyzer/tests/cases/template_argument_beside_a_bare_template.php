<?php

declare(strict_types=1);

/**
 * @template W
 *
 * @param list<W>|W $value
 *
 * @return W
 */
function first_or_self(mixed $value): mixed
{
    return $value;
}

/**
 * @template W
 *
 * @param iterable<array-key, W>|W $value
 *
 * @return W
 */
function any_or_self(mixed $value): mixed
{
    return $value;
}

/**
 * @template TList of list<int>
 *
 * @param TList $numbers
 */
function from_a_list(array $numbers): int
{
    return first_or_self($numbers);
}

/**
 * @template TValue of list<int>|string
 *
 * @param TValue $value
 */
function from_a_list_or_a_string(array|string $value): int|string
{
    return first_or_self($value);
}

/**
 * @template TMap of array<string, string>|int
 *
 * @param TMap $value
 */
function from_a_map_or_a_number(array|int $value): int|string
{
    return any_or_self($value);
}

/**
 * @template TObject of object
 *
 * @param TObject $value
 *
 * @return TObject
 */
function from_an_object(object $value): object
{
    return first_or_self($value);
}
