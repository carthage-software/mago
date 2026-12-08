<?php

declare(strict_types=1);

/** @template T */
interface Comparable
{
    /** @param T $other */
    public function compareTo(mixed $other): int;
}

/** @implements Comparable<Num> */
final class Num implements Comparable
{
    public function compareTo(mixed $other): int
    {
        return 0;
    }
}

/**
 * @template T of Comparable<T>
 *
 * @param T $first
 * @param T $second
 *
 * @return T
 */
function max_of(Comparable $first, Comparable $second): Comparable
{
    return $first->compareTo($second) >= 0 ? $first : $second;
}

function largest(Num $first, Num $second): Num
{
    return max_of($first, $second);
}

final class Model
{
}

/**
 * @template Model of Model
 *
 * @param Model $model
 *
 * @return Model
 */
function same_model(object $model): object
{
    return $model;
}

/** @template T of Ordered<T> */
interface Ordered
{
    /** @param T $other */
    public function before(mixed $other): bool;
}
