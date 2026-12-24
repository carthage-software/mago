<?php

declare(strict_types=1);

/**
 * @template T
 *
 * @param class-string<T> $class
 *
 * @return T
 */
function new_of_unbounded_class_string(string $class): mixed
{
    /** @mago-expect analysis:unknown-class-instantiation */
    return new $class();
}
