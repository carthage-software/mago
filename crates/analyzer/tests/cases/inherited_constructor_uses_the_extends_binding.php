<?php

declare(strict_types=1);

/**
 * @template T
 */
class Box
{
    /**
     * @param T $value
     */
    public function __construct(
        public mixed $value,
    ) {}
}

/**
 * @extends Box<int>
 */
final class IntBox extends Box
{
}

/**
 * @template U
 *
 * @extends Box<U>
 */
final class Wrapper extends Box
{
}

function valid(): int
{
    $box = new IntBox(1);
    $wrapper = new Wrapper('s');

    return $box->value;
}

function invalid(): void
{
    // @mago-expect analysis:invalid-argument
    new IntBox('x');
}
