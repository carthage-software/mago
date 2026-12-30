<?php

/**
 * @template T
 *
 * @param list<T> $values
 *
 * @return list<T>
 */
function take(array $values, int $count): array
{
    return array_slice($values, 0, $count);
}

/**
 * @template Tk of array-key
 * @template Tv
 * @template Tu
 *
 * @param array<Tk, Tv> $values
 * @param (Closure(Tv): Tu) $function
 *
 * @return ($values is non-empty-array ? non-empty-array<Tk, Tu> : array<Tk, Tu>)
 */
function map(array $values, Closure $function): array
{
    $result = [];
    foreach ($values as $key => $value) {
        $result[$key] = $function($value);
    }

    return $result;
}

/**
 * @template T of int
 *
 * @param T $first
 * @param T $second
 *
 * @return T
 */
function smallest(int $first, int $second): int
{
    return $first < $second ? $first : $second;
}

/**
 * @template T
 *
 * @param iterable<T> $values
 * @param T $value
 */
function contains(iterable $values, mixed $value): bool
{
    foreach ($values as $item) {
        if ($item === $value) {
            return true;
        }
    }

    return false;
}

final class Box
{
    /**
     * @template T
     *
     * @param list<T> $values
     *
     * @return list<T>
     */
    public function values(array $values, int $_count): array
    {
        return $values;
    }

    /**
     * @template T
     *
     * @param list<T> $values
     *
     * @return list<T>
     */
    public static function all(int $_count, array $values): array
    {
        return $values;
    }
}

/**
 * @param list<int> $numbers
 *
 * @return list<int>
 */
function pipe_take(array $numbers): array
{
    return $numbers |> take(?, 3);
}

/**
 * @param non-empty-array<string, int> $numbers
 *
 * @return non-empty-array<string, int>
 */
function pipe_map(array $numbers): array
{
    return $numbers |> map(?, static fn(int $one): int => $one + 1);
}

/**
 * @param array<string, array{name: string}> $rows
 *
 * @return array<string, string>
 */
function pipe_map_contextual(array $rows): array
{
    return $rows |> map(?, static fn(array $row): string => $row['name']);
}

/** @param int<10, max> $number */
function pipe_literal(int $number): int
{
    return $number |> smallest(?, 2_147_483_647);
}

/** @param list<string> $names */
function pipe_contains(array $names): bool
{
    return $names |> contains(?, 'a');
}

/**
 * @param list<int> $numbers
 *
 * @return list<int>
 */
function pipe_methods(Box $box, array $numbers): array
{
    return $numbers
        |> $box->values(?, 1)
        |> Box::all(1, ?)
        |> Box::all(values: ?, _count: 1)
        |> Box::all(1, ...)
        |> (Box::all(1, ?));
}

function pipe_invalid(string $names): void
{
    // @mago-expect analysis:invalid-argument
    $names |> take(?, 1);
}

function pipe_two_placeholders(int $number): int
{
    // @mago-expect analysis:too-few-arguments
    return $number |> smallest(?, ?);
}
