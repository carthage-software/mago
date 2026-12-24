<?php

interface ThrowsIntersectedNullableAliasMarker {}

class ThrowsIntersectedNullableAliasError extends Exception implements ThrowsIntersectedNullableAliasMarker {}

/**
 * @psalm-type Nullable = ThrowsIntersectedNullableAliasMarker|null
 */
final class ThrowsIntersectedNullableAlias
{
    /**
     * @throws Nullable&Throwable
     */
    public function fail(): void
    {
        throw new ThrowsIntersectedNullableAliasError();
    }
}
