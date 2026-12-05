<?php

declare(strict_types=1);

/**
 * @template T
 */
interface Box
{
    /**
     * @return T
     */
    public function get(): mixed;
}

interface Marker
{
}

final class C
{
}

final class D
{
}

/**
 * @param Box<C>&Marker $box
 */
function takes(Box&Marker $box): void
{
}

/**
 * @param Box<C>&Marker $first
 * @param Marker&Box<C> $second
 */
function same_parameters(Box&Marker $first, Box&Marker $second): void
{
    takes($first);
    takes($second);
}

/**
 * @param Box<D>&Marker $box
 *
 * @return Box<C>&Marker
 */
function other_parameters(Box&Marker $box): Box&Marker
{
    // @mago-expect analysis:possibly-invalid-argument
    takes($box);

    // @mago-expect analysis:invalid-return-statement
    return $box;
}
