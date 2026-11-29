<?php

declare(strict_types=1);

/**
 * @template T
 * @template R
 *
 * @param list<T> $list
 * @param (Closure(T): R) $function
 *
 * @return list<R>
 */
function map(array $list, Closure $function): array
{
    $result = [];
    foreach ($list as $value) {
        $result[] = $function($value);
    }

    return $result;
}

/**
 * @template T
 *
 * @param T $value
 *
 * @return T
 */
function identity(mixed $value): mixed
{
    return $value;
}

/**
 * @template T
 *
 * @param list<T> $list
 *
 * @return list<T>
 */
function copy_list(array $list): array
{
    return $list;
}

/**
 * @param list<int> $values
 *
 * @return list<int>
 */
function bare(array $values): array
{
    return map($values, identity(...));
}

/**
 * @param list<list<int>> $values
 *
 * @return list<list<int>>
 */
function nested(array $values): array
{
    return map($values, copy_list(...));
}

/**
 * @param list<list<int>> $values
 *
 * @return list<list<int>>
 */
function control(array $values): array
{
    return map($values, static fn (array $row): array => copy_list($row));
}

/**
 * @template T
 *
 * @param array<string, T> $values
 *
 * @return list<T>
 */
function values_of(array $values): array
{
    return array_values($values);
}

/**
 * @param list<array<string, int>> $rows
 *
 * @return list<list<int>>
 */
function keyed(array $rows): array
{
    return map($rows, values_of(...));
}

/**
 * @template T
 */
final class Box
{
    /**
     * @param T $value
     */
    public function __construct(
        public readonly mixed $value,
    ) {}
}

/**
 * @template T
 *
 * @param Box<T> $box
 *
 * @return T
 */
function unbox(Box $box): mixed
{
    return $box->value;
}

/**
 * @param list<Box<int>> $boxes
 *
 * @return list<int>
 */
function boxed(array $boxes): array
{
    return map($boxes, unbox(...));
}

/**
 * @param list<int> $values
 *
 * @return list<list<int>>
 */
function mismatch(array $values): array
{
    return map($values, copy_list(...));
}
