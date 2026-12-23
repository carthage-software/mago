<?php

declare(strict_types=1);

/**
 * @template T of object
 *
 * @param T $value
 *
 * @return T&Countable
 *
 * @throws Exception
 */
function template_intersection_countable(object $value): object
{
    throw new Exception('Not implemented.');
}

/**
 * @param callable-object $callable
 *
 * @throws Exception
 */
function template_intersection_reaches_every_union_member(object $callable): int
{
    $countable = template_intersection_countable($callable);
    $countable();

    return count($countable);
}
