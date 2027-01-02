<?php

declare(strict_types=1);

/** @return ($flag is true ? string : int) */
function map_text_or_length(string $value, bool $flag = false): int|string
{
    return $flag ? $value : strlen($value);
}

/** @return ($second is null ? 1 : 2) */
function map_count_given(int $_first, ?int $second = null): int
{
    return $second === null ? 1 : 2;
}

/**
 * @template T
 *
 * @param T $first
 * @param T $second
 *
 * @return list{T, T}
 */
function map_pair(mixed $first, mixed $second): array
{
    return [$first, $second];
}

/**
 * @template T
 *
 * @param T $value
 *
 * @return (T is string ? int : T)
 */
function map_measure(mixed $value): mixed
{
    return is_string($value) ? strlen($value) : $value;
}

/** @template T */
final class MapBox
{
    /** @param T $value */
    public function __construct(private mixed $value) {}

    /** @return T */
    public function get(int $_index): mixed
    {
        return $this->value;
    }
}

/**
 * @param list<non-empty-string> $names
 * @param array<string, non-empty-string> $by_key
 *
 * @return list<non-empty-string>
 */
function map_lowercase(array $names, array $by_key): array
{
    \Mago\confirm(array_map(strtoupper(...), $by_key), 'array<string, uppercase-non-empty-string>');

    return array_map('strtolower', $names);
}

/**
 * @param list<string> $names
 * @param list<int> $ints
 * @param list<list<int>> $rows
 * @param MapBox<string> $box
 */
function map_all(array $names, array $ints, array $rows, MapBox $box): void
{
    \Mago\confirm(array_map('map_text_or_length', $names), 'list<int>');
    \Mago\confirm(array_map('map_text_or_length', ['a', 'bc']), 'list{int, int}');
    \Mago\confirm(array_map('map_text_or_length', ['a', 'b'], [true, true]), 'non-empty-list<string>');
    \Mago\confirm(array_map('map_text_or_length', $names, [true, false]), 'non-empty-list<int|string>');
    \Mago\confirm(array_map('map_count_given', $ints), 'list<int(1)>');
    \Mago\confirm(array_map('map_count_given', $ints, $ints), 'list<int(2)>');
    \Mago\confirm(array_map('map_count_given', [1, 2], [3]), 'non-empty-list<int(1)|int(2)>');
    \Mago\confirm(array_map('print_r', $ints, [true]), 'non-empty-list<non-empty-string>');

    \Mago\confirm(array_map('map_pair', ['a' => 1], ['b' => 'x']), "non-empty-list<list{int(1)|string('x'), int(1)|string('x')}>");
    \Mago\confirm(array_map('map_measure', ['a' => 1, 'b' => 'x']), "array{'a': int(1), 'b': int}");
    \Mago\confirm(array_map($box->get(...), [1, 2]), 'list{string, string}');

    \Mago\confirm(array_map('array_values', $rows), 'list<list<int>>');
    \Mago\confirm(array_map('array_values', [['a']]), "list{non-empty-list<string('a')>}");
    \Mago\confirm(array_map('min', [1], [2]), 'non-empty-list<int(1)|int(2)>');
    \Mago\confirm(array_map(max(...), ['k' => 1], [2]), 'non-empty-list<int(1)|int(2)>');
}

/**
 * @template T
 *
 * @param T $value
 * @param list<int> $ints
 *
 * @return list<T>
 */
function map_to_outer_template(mixed $value, array $ints): array
{
    return array_map(static fn(int $_first, int $_second): mixed => $value, $ints, $ints);
}

/**
 * @template T
 *
 * @param T $first
 * @param T $second
 *
 * @return T
 */
function map_either(mixed $first, mixed $second): mixed
{
    return $first ?? $second;
}

\Mago\confirm(array_map(max(...), [1], [2], ['a']), "non-empty-list<int(1)|int(2)|string('a')>");
array_map('max', [], [1]);
array_map('max', [1], [2], ['a']);
array_map('map_either', [1], ['x', 'y']);
array_map('array_merge', ['k' => [1]], ['l' => ['a']]);
