<?php

declare(strict_types=1);

class TemplateSorter
{
    public static function compare(string $a, string $b): int
    {
        return $a <=> $b;
    }
}

/**
 * @template T of class-string<TemplateSorter>
 *
 * @param T $class
 *
 * @return callable(string, string): int
 */
function sorter_callable(string $class): callable
{
    return [$class, 'compare'];
}

/**
 * @template T of class-string<TemplateSorter>
 *
 * @param T $class
 */
function sorter_call(string $class): int
{
    $compare = [$class, 'compare'];

    return $compare('a', 'b');
}

/**
 * @template T of class-string<TemplateSorter>
 *
 * @param T $class
 */
function sorter_without_the_method(string $class): callable
{
    return [$class, 'missing']; // @mago-expect analysis:less-specific-nested-return-statement
}

/**
 * @template T of class-string
 *
 * @param T $class
 */
function any_class(string $class): callable
{
    return [$class, 'compare']; // @mago-expect analysis:less-specific-nested-return-statement
}
