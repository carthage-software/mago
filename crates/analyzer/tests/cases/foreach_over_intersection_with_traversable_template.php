<?php

declare(strict_types=1);

interface ForeachIntersectionNamed {}

function foreach_intersection_take_int(int $value): void
{
    echo $value;
}

function foreach_intersection_take_string(string $value): void
{
    echo $value;
}

/**
 * @template T of Traversable<int, string>
 *
 * @param ForeachIntersectionNamed&T $items
 */
function foreach_over_named_and_traversable_template(object $items): void
{
    foreach ($items as $key => $value) {
        foreach_intersection_take_int($key);
        foreach_intersection_take_string($value);
    }
}

/**
 * @template T
 *
 * @param T&Traversable<int, string> $items
 */
function foreach_over_template_and_traversable(object $items): void
{
    foreach ($items as $key => $value) {
        foreach_intersection_take_int($key);
        foreach_intersection_take_string($value);
    }
}
