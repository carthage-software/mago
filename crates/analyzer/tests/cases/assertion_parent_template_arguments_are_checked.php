<?php

declare(strict_types=1);

/**
 * @template T
 */
abstract class AssertionParentBase
{
    /**
     * @param T $value
     */
    public function __construct(
        public readonly mixed $value,
    ) {}
}

/**
 * @extends AssertionParentBase<int>
 */
final class AssertionParentChild extends AssertionParentBase
{
    /**
     * @psalm-assert parent<int, string> $other
     *
     * @throws InvalidArgumentException
     */
    public function assertTooMany(object $other): void // @mago-expect analysis:excess-template-parameter
    {
        if (!$other instanceof AssertionParentBase) {
            throw new InvalidArgumentException('Not a base.');
        }
    }

    /**
     * @psalm-assert parent<int> $other
     *
     * @throws InvalidArgumentException
     */
    public function assertValid(object $other): void
    {
        if (!$other instanceof AssertionParentBase) {
            throw new InvalidArgumentException('Not a base.');
        }
    }
}
