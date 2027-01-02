<?php

declare(strict_types=1);

/**
 * @template T of object
 *
 * @param class-string $class
 * @param class-string<T> $template_class
 */
function throw_new_unknown(string $class, string $template_class, bool $flag): never
{
    if ($flag) {
        throw new $class('message'); // @mago-expect analysis:unknown-class-instantiation
    }

    throw new $template_class('message'); // @mago-expect analysis:unknown-class-instantiation
}

/**
 * @param class-string<stdClass> $class
 */
function throw_new_known(string $class): never
{
    throw new $class(); // @mago-expect analysis:invalid-throw,unsafe-instantiation
}

function throw_any_object(object $object): never
{
    throw $object; // @mago-expect analysis:invalid-throw
}
