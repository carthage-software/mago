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

/**
 * @template TV
 *
 * @param Marker&Box<TV> $box
 *
 * @return TV
 */
function unwrap(object $box): mixed
{
    return $box->get();
}

/**
 * @template TV
 *
 * @param list<Marker&Box<TV>> $boxes
 *
 * @return list<TV>
 */
function unwrap_all(array $boxes): array
{
    return array_map(static fn(Box $box): mixed => $box->get(), $boxes);
}

/**
 * @param Marker&Box<int> $box
 */
function direct(object $box): int
{
    return unwrap($box);
}

/**
 * @param list<Marker&Box<int>> $boxes
 *
 * @return list<int>
 */
function nested(array $boxes): array
{
    return unwrap_all($boxes);
}

/**
 * @param Marker&Box<int> $box
 */
function wrong(object $box): string
{
    // @mago-expect analysis:invalid-return-statement
    return unwrap($box);
}
