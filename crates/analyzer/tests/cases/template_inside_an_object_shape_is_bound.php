<?php

declare(strict_types=1);

/**
 * @template T
 *
 * @param T $x
 *
 * @return object{foo: T}
 */
function template_object_shape_wrap(mixed $x): object
{
    return (object) ['foo' => $x];
}

/** @return 1 */
function template_object_shape_unwrap(): int
{
    return template_object_shape_wrap(1)->foo;
}
