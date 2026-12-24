<?php

interface IterableIntersectedWithObjectA
{
    public function total(): int;
}

interface IterableIntersectedWithObjectB
{
    public function total(): string;
}

/**
 * @param iterable<int>&IterableIntersectedWithObjectA $iterable
 */
function iterable_intersected_with_object(object $iterable): int
{
    return $iterable->total();
}

/**
 * @template T of IterableIntersectedWithObjectA|IterableIntersectedWithObjectB
 *
 * @param iterable<int>&T $iterable
 */
function iterable_intersected_with_template(object $iterable): int|string
{
    return $iterable->total();
}

/**
 * @param iterable<int>&IterableIntersectedWithObjectA $iterable
 *
 * @return list<int>
 */
function iterable_intersected_with_object_values(object $iterable): array
{
    echo $iterable::class;

    $values = [];
    foreach ($iterable as $value) {
        $values[] = $value;
    }

    return $values;
}
