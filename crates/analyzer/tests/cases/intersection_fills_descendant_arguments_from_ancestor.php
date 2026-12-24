<?php

declare(strict_types=1);

/**
 * @template T
 */
interface IntersectionAncestorQuery
{
    /**
     * @return T
     */
    public function result(): mixed;
}

/**
 * @template T
 *
 * @extends IntersectionAncestorQuery<T>
 */
interface IntersectionCacheableQuery extends IntersectionAncestorQuery
{
}

/**
 * @param IntersectionCacheableQuery<string> $_query
 */
function intersection_take_cacheable(IntersectionCacheableQuery $_query): void
{
}

function intersection_take_string(string $_value): void
{
}

/**
 * @param IntersectionCacheableQuery&IntersectionAncestorQuery<string> $query
 */
function intersection_fills_descendant_arguments_from_ancestor(object $query): void
{
    intersection_take_cacheable($query);
    intersection_take_string($query->result());
}
