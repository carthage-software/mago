<?php

declare(strict_types=1);

/**
 * @template T
 */
interface InstanceofGenericKeepsChildBoundBase
{
    /**
     * @return T
     */
    public function get(): mixed;
}

/**
 * @template V of int
 *
 * @implements InstanceofGenericKeepsChildBoundBase<V>
 */
final class InstanceofGenericKeepsChildBoundInt implements InstanceofGenericKeepsChildBoundBase
{
    /**
     * @param V $value
     */
    public function __construct(
        private int $value,
    ) {}

    /**
     * @return V
     */
    public function get(): int
    {
        return $this->value;
    }
}

/**
 * @param InstanceofGenericKeepsChildBoundInt<int> $value
 */
function instanceof_generic_keeps_child_bound_take(InstanceofGenericKeepsChildBoundInt $value): int
{
    return $value->get();
}

/**
 * @param InstanceofGenericKeepsChildBoundBase<mixed> $value
 */
function instanceof_generic_keeps_child_bound(InstanceofGenericKeepsChildBoundBase $value): int
{
    if ($value instanceof InstanceofGenericKeepsChildBoundInt) {
        return instanceof_generic_keeps_child_bound_take($value);
    }

    return 0;
}
