<?php

declare(strict_types=1);

/**
 * @template T of object
 *
 * @param class-string<T> $class
 *
 * @return T
 *
 * @throws InvalidArgumentException
 */
function class_exists_keeps_template_class_string(string $class): object
{
    if (!class_exists($class)) {
        throw new InvalidArgumentException('Not a class.');
    }

    // @mago-expect analysis:unknown-class-instantiation
    return new $class();
}
