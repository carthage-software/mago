<?php

declare(strict_types=1);

/**
 * @template T
 */
final class VarianceKeptBox
{
    /**
     * @param T $value
     */
    public function set(mixed $value): void
    {
    }
}

/**
 * @param VarianceKeptBox<*> $star
 * @param VarianceKeptBox<covariant int> $covariant
 */
function instanceof_keeps_call_site_variance(object $star, object $covariant): void
{
    // @mago-expect analysis:redundant-condition-given-docblock-type
    if ($star instanceof VarianceKeptBox) {
        // @mago-expect analysis:possibly-invalid-argument
        $star->set(1);
    }

    // @mago-expect analysis:redundant-condition-given-docblock-type
    if ($covariant instanceof VarianceKeptBox) {
        // @mago-expect analysis:possibly-invalid-argument
        $covariant->set(1);
    }
}
