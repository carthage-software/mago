<?php

declare(strict_types=1);

/**
 * @template K
 * @template V
 */
final class GenericObjectShapePair
{
    /**
     * @param K $key
     * @param V $value
     */
    public function __construct(
        public mixed $key,
        public mixed $value,
    ) {}
}

/**
 * @param object{key: int, value: string} $_object
 */
function generic_object_shape_takes(object $_object): void
{
}

/**
 * @param object{value: int} $_object
 */
function generic_object_shape_takes_int_value(object $_object): void
{
}

/**
 * @param GenericObjectShapePair<int, string> $pair
 */
function generic_object_shape_pass(GenericObjectShapePair $pair): void
{
    generic_object_shape_takes($pair);

    // @mago-expect analysis:invalid-argument
    generic_object_shape_takes_int_value($pair);
}
