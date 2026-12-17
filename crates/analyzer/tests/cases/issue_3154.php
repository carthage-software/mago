<?php

declare(strict_types=1);

/**
 * @template T
 */
interface Issue3154Collection
{
    /**
     * @return T
     */
    public function first(): mixed;
}

/**
 * @template PK of positive-int|non-empty-string
 */
abstract class Issue3154Entity
{
    /** @var PK|null */
    public mixed $key = null;
}

/**
 * @extends Issue3154Entity<positive-int>
 */
final class Issue3154Product extends Issue3154Entity
{
}

/**
 * @extends Issue3154Entity<non-empty-string>
 */
final class Issue3154Tag extends Issue3154Entity
{
}

/**
 * @template PK of positive-int|non-empty-string
 * @template E of Issue3154Entity<PK>
 */
abstract class Issue3154EntityCollection
{
    /**
     * @param Issue3154Collection<E>|null $entities
     */
    final public function __construct(
        public ?Issue3154Collection $entities = null,
    ) {}
}

/**
 * @extends Issue3154EntityCollection<positive-int, Issue3154Product>
 */
final class Issue3154Products extends Issue3154EntityCollection
{
}

/**
 * @param Issue3154Collection<Issue3154Product> $products
 */
function issue_3154_products(Issue3154Collection $products): Issue3154Products
{
    return new Issue3154Products($products);
}

/**
 * @param Issue3154Collection<Issue3154Tag> $tags
 */
function issue_3154_tags(Issue3154Collection $tags): Issue3154Products
{
    // @mago-expect analysis:template-constraint-violation,possibly-invalid-argument
    return new Issue3154Products($tags);
}
