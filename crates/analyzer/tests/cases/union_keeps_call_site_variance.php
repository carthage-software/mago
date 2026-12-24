<?php

declare(strict_types=1);

class UnionVarianceAnimal
{
}

final class UnionVarianceDog extends UnionVarianceAnimal
{
}

/**
 * @template T
 */
final class UnionVarianceBox
{
    /**
     * @param T $value
     */
    public function set(mixed $value): void
    {
    }
}

/**
 * @param UnionVarianceBox<covariant UnionVarianceAnimal>|null $box
 */
function union_keeps_call_site_variance(mixed $box): void
{
    if ($box !== null) {
        // @mago-expect analysis:possibly-invalid-argument
        $box->set(new UnionVarianceDog());
    }
}
