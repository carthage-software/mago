<?php

declare(strict_types=1);

class StarBoundEntity
{
}

class StarBoundSubEntity extends StarBoundEntity
{
}

/**
 * @template TElement of StarBoundEntity
 */
class StarBoundCollection
{
    /**
     * @param TElement $value
     */
    public function __construct(
        public mixed $value,
    ) {}
}

/**
 * @template-covariant TElement of StarBoundEntity
 */
final class StarBoundCovariantCollection
{
    /**
     * @param TElement $value
     */
    public function __construct(
        public readonly mixed $value,
    ) {}
}

/**
 * @param StarBoundCollection<covariant StarBoundEntity> $_collection
 */
function star_bound_take_any(StarBoundCollection $_collection): void
{
}

/**
 * @param StarBoundCovariantCollection<StarBoundEntity> $_collection
 */
function star_bound_take_covariant(StarBoundCovariantCollection $_collection): void
{
}

/**
 * @param StarBoundCollection<covariant StarBoundSubEntity> $_collection
 */
function star_bound_take_sub(StarBoundCollection $_collection): void
{
}

/**
 * @param StarBoundCollection<*> $star
 * @param StarBoundCovariantCollection<*> $covariant_star
 */
function star_projection_fits_covariant_bound(StarBoundCollection $star, StarBoundCovariantCollection $covariant_star): void
{
    star_bound_take_any($star);
    star_bound_take_covariant($covariant_star);

    // @mago-expect analysis:less-specific-argument
    star_bound_take_sub($star);
}
